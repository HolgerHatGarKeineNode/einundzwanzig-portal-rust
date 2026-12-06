"""Per-side base directories: no app ever writes into the reference bundle or the candidate's tree.

laravel-rust resolves every disk root and storage_path() against APP_BASE_PATH (laravel-rust-core 0.1.3
src/config/app.rs `#[env("APP_BASE_PATH", default = ".")]`; laravel-rust-http 0.1.3 src/storage.rs
`self.base_path.join(&config.root)`). Each side therefore runs from a base directory that links every entry
of its tree except `storage`, `.env` and `public`:

- `storage` is a fresh per-side tree with the run's Passport key pair linked in (the app reads
  storage/oauth-private.key and oauth-public.key as Passport does when PASSPORT_*_KEY is unset). Both sides
  get the same pair, so an access token either side signs verifies on both. LARAVEL_STORAGE_PATH points
  there as well.
- `.env` is left out: every setting comes from the process env (config.build_app_env).
- `public` is a real directory linking the tree's entries except `bitfest`, which links the deck tracked in
  this repository (public/bitfest). A release bundle leaves the deck out on purpose and production links it
  in at deploy time, so both sides get the same source and the deck is compared like any other file.

`untouched_guard` takes the top-level entries of the trees' real public disks before a run and fails the run
when they changed: an upload that bypassed the base directory would add a media directory there.
"""

from __future__ import annotations

import os

from .config import NEW_ROOT
from .errors import HarnessError

STORAGE_DIRS = ("app/public", "app/private", "framework/cache/data", "framework/sessions", "framework/views",
                "framework/testing", "logs", "media-library/temp")
PASSPORT_KEYS = ("oauth-private.key", "oauth-public.key")
# .claude (agent worktrees) and tools (parity runs link back into the tree) are never app inputs;
# linking them let test runners recurse into old runs.
NOT_LINKED = {"storage", ".env", "public", ".claude", "tools"}
BITFEST = os.path.join(NEW_ROOT, "public", "bitfest")


def _tree(root):
    for d in STORAGE_DIRS:
        os.makedirs(os.path.join(root, d), mode=0o755, exist_ok=True)
    return root


def passport_key_dir(run_dir):
    """A Passport key pair generated once per run, shared by every side of the run."""
    generated = os.path.join(run_dir, "passport-keys")
    if not all(os.path.exists(os.path.join(generated, entry)) for entry in PASSPORT_KEYS):
        from cryptography.hazmat.primitives import serialization
        from cryptography.hazmat.primitives.asymmetric import rsa

        key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
        os.makedirs(generated, mode=0o700, exist_ok=True)
        pems = {"oauth-private.key": key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8,
                                                       serialization.NoEncryption()),
                "oauth-public.key": key.public_key().public_bytes(serialization.Encoding.PEM,
                                                                  serialization.PublicFormat.SubjectPublicKeyInfo)}
        for entry, pem in pems.items():
            fd = os.open(os.path.join(generated, entry), os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
            with os.fdopen(fd, "wb") as fh:
                fh.write(pem)
    return generated


def _link_entries(source, target, skip):
    for entry in sorted(os.listdir(source)):
        if entry not in skip and not os.path.lexists(os.path.join(target, entry)):
            os.symlink(os.path.join(source, entry), os.path.join(target, entry))


def app_base(run_dir, name, tree):
    """(base directory = cwd, storage root, env) for one side running the app of `tree`."""
    base = os.path.join(run_dir, "app-base", name)
    os.makedirs(os.path.join(base, "public"), mode=0o755, exist_ok=True)
    _link_entries(tree, base, NOT_LINKED)
    if os.path.isdir(os.path.join(tree, "public")):
        _link_entries(os.path.join(tree, "public"), os.path.join(base, "public"), {"bitfest"})
    if not os.path.lexists(os.path.join(base, "public", "bitfest")):
        os.symlink(BITFEST, os.path.join(base, "public", "bitfest"))
    root = _tree(os.path.join(base, "storage"))
    keys = passport_key_dir(run_dir)
    for entry in PASSPORT_KEYS:
        if not os.path.lexists(os.path.join(root, entry)):
            os.symlink(os.path.join(keys, entry), os.path.join(root, entry))
    return base, root, {"APP_BASE_PATH": base, "LARAVEL_STORAGE_PATH": root}


def public_disks(trees):
    """The real trees no write scenario may touch."""
    return [os.path.join(tree, "storage", "app", "public") for tree in trees]


def snapshot(paths):
    out = {}
    for path in paths:
        try:
            out[path] = sorted(os.listdir(path))
        except FileNotFoundError:
            out[path] = None
    return out


def untouched_guard(before):
    after = snapshot(list(before))
    changed = [p for p in before if before[p] != after[p]]
    if changed:
        raise HarnessError(f"a write scenario changed a real storage tree: {changed} (the per-side storage override "
                           "did not hold); clean it up by hand and fix the override")


def files(root):
    """{relative path under app/public: absolute path} of one side's public disk."""
    public = os.path.join(root, "app", "public")
    out = {}
    for dirpath, _dirs, names in os.walk(public):
        for n in names:
            full = os.path.join(dirpath, n)
            out[os.path.relpath(full, public)] = full
    return out
