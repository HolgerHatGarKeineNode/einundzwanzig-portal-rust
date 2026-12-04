"""Per-side storage roots for write scenarios: no app ever writes into OLD's or NEW's own storage tree.

OLD: Laravel's documented override LARAVEL_STORAGE_PATH (Illuminate\\Foundation\\Application::storagePath reads
$_ENV, then $_SERVER) points at an empty per-side tree with the directories the framework expects. OLD's
Passport keys are linked in read-only (Passport reads them from storage_path()); an OLD checkout without keys gets
a pair generated per run (passport_key_dir).

NEW: laravel-rust resolves every disk root and storage_path() against APP_BASE_PATH (laravel-rust-core 0.1.3
src/config/app.rs `#[env("APP_BASE_PATH", default = ".")]`; laravel-rust-http 0.1.3 src/storage.rs
`self.base_path.join(&config.root)`). NEW therefore runs from a per-side base directory that links every
entry of NEW's tree except `storage`, which is a fresh per-side tree with OLD's Passport keys linked in like
on the OLD side (NEW reads storage/oauth-private.key and oauth-public.key as Passport does). LARAVEL_STORAGE_PATH is set as well, so
NEW code that reads the same variable as OLD lands in the same place.

PHP's built-in server (OLD's `artisan serve`) runs with variables_order GPCS: the variable is in the process
environment (ServeCommand --no-reload passes $_ENV through) but neither $_ENV nor $_SERVER of a request holds
it, so storagePath() fell back to OLD's tree (measured 2026-12-02: an upload landed in OLD's
storage/app/public/<media id>). `php_prepend` adds an auto_prepend_file to the run's PHP ini scan directory
that copies LARAVEL_STORAGE_PATH from getenv() into $_SERVER and $_ENV, for that one variable only.

`untouched_guard` takes the top-level entries of the real public disks before a run and fails the run when
they changed: an upload that bypassed the override would add a media directory there.
"""

from __future__ import annotations

import os

from .config import new_root
from .errors import HarnessError

STORAGE_DIRS = ("app/public", "app/private", "framework/cache/data", "framework/sessions", "framework/views",
                "framework/testing", "logs", "media-library/temp")
OLD_LINKED = ("oauth-private.key", "oauth-public.key")


def _tree(root):
    for d in STORAGE_DIRS:
        os.makedirs(os.path.join(root, d), mode=0o755, exist_ok=True)
    return root


def passport_key_source(config):
    """'old' when OLD's storage/ holds both Passport keys, 'none' when it holds neither; anything in between fails.

    A half pair or a dangling link is a broken checkout, not a fresh one: generating a pair then would hide
    it behind a run that passes against keys OLD never had."""
    real = os.path.join(config["PARITY_OLD_ROOT"], "storage")
    present, broken = [], []
    for entry in OLD_LINKED:
        path = os.path.join(real, entry)
        if os.path.exists(path):
            present.append(entry)
        elif os.path.lexists(path):
            broken.append(entry)
    if broken:
        raise HarnessError(f"Passport key link dangles in {real}: {', '.join(broken)}")
    if len(present) == len(OLD_LINKED):
        return "old"
    if present:
        raise HarnessError(f"OLD's {real} holds only {present[0]} of the Passport key pair")
    return "none"


def passport_key_dir(run_dir, config):
    """OLD's storage/ when it holds both Passport keys, else a key pair generated once per run.

    A fresh checkout of OLD carries no keys (gitignored; production has its own): without them every request
    that reaches the passport guard ends in a 500 (CryptKey "Invalid key supplied"), not in OLD's answer. A
    throwaway pair under the run directory keeps OLD and NEW on the same pair, as the real one would."""
    if passport_key_source(config) == "old":
        return os.path.join(config["PARITY_OLD_ROOT"], "storage")
    generated = os.path.join(run_dir, "passport-keys")
    if not all(os.path.exists(os.path.join(generated, entry)) for entry in OLD_LINKED):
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


def _link_passport_keys(root, run_dir, config):
    source = passport_key_dir(run_dir, config)
    for entry in OLD_LINKED:
        if not os.path.lexists(os.path.join(root, entry)):
            os.symlink(os.path.join(source, entry), os.path.join(root, entry))


def old_storage(run_dir, name, config):
    """(storage root, env) for an OLD side.

    The root ends in `storage` as in a real checkout: OLD cuts media paths at `storage/app/`
    (Meetup::logoSquare, `str($media->getPath())->after('storage/app/')`), and a root without that segment
    put each side's absolute path into the URL."""
    root = _tree(os.path.join(run_dir, "storage", name, "storage"))
    _link_passport_keys(root, run_dir, config)
    return root, {"LARAVEL_STORAGE_PATH": root}


def new_base(run_dir, name, config):
    """(base directory = cwd, storage root, env) for a NEW side."""
    base = os.path.join(run_dir, "new-base", name)
    os.makedirs(base, mode=0o755, exist_ok=True)
    tree = new_root(config)
    for entry in sorted(os.listdir(tree)):
        if entry == "storage" or os.path.lexists(os.path.join(base, entry)):
            continue
        os.symlink(os.path.join(tree, entry), os.path.join(base, entry))
    root = _tree(os.path.join(base, "storage"))
    # The same key pair as OLD (NEW reads storage/oauth-*.key like Passport when PASSPORT_*_KEY is unset), so
    # an access token either side signs verifies on both.
    _link_passport_keys(root, run_dir, config)
    return base, root, {"APP_BASE_PATH": base, "LARAVEL_STORAGE_PATH": root}


PREPEND_PHP = """<?php
// parity harness: per-side storage root (tools/parity/lib/storage_roots.py)
$parityStorage = getenv('LARAVEL_STORAGE_PATH');
if ($parityStorage !== false && $parityStorage !== '') {
    $_SERVER['LARAVEL_STORAGE_PATH'] = $_ENV['LARAVEL_STORAGE_PATH'] = $parityStorage;
}
"""


def php_prepend(ini_dir):
    """Add the storage prepend to the PHP ini scan directory the OLD sides already use (PHP_INI_SCAN_DIR)."""
    path = os.path.join(ini_dir, "parity-storage-prepend.php")
    with open(path, "w") as fh:
        fh.write(PREPEND_PHP)
    with open(os.path.join(ini_dir, "98-parity-storage.ini"), "w") as fh:
        fh.write(f"auto_prepend_file={path}\n")
    return path


def public_disks(config):
    """The real trees no write scenario may touch."""
    return [os.path.join(config["PARITY_OLD_ROOT"], "storage", "app", "public"),
            os.path.join(new_root(config), "storage", "app", "public")]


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
