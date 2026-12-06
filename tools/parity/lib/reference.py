"""The pinned reference: a complete release bundle of an owner-approved NEW release.

The reference store (PARITY_REFERENCE_DIR, default .work/reference, gitignored) holds a copy of the bundle
under `bundle/` (binary, bootstrap/ssr, lang, resources/views, public, database, node_modules) and
`manifest.json`: the git sha the bundle was built from and the sha256 of its binary. Every run hashes the
binary again and refuses (exit 2) when it no longer matches, so a reference cannot drift unnoticed.

Promoting a new reference after an approved release is one explicit step, `--set-reference DIR`: the bundle
is copied into the store (the source is only read) and the manifest rewritten. Nothing else writes there.
"""

from __future__ import annotations

import datetime as dt
import hashlib
import json
import os
import re
import shutil
import subprocess

from .config import BINARY_NAME, NEW_ROOT
from .errors import HarnessError

MANIFEST = "manifest.json"
BUNDLE = "bundle"
# What a release bundle must contain for the reference to answer like production (public/bitfest is not part
# of it: production links it in at deploy time, see storage_roots.app_base).
BUNDLE_ENTRIES = (BINARY_NAME, "bootstrap/ssr", "lang", "resources/views", "public/build", "database", "node_modules")
SHA = re.compile(r"[0-9a-f]{7,40}")


def binary_sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def missing_entries(directory):
    return [e for e in BUNDLE_ENTRIES if not os.path.exists(os.path.join(directory, e))]


def load(store):
    """{"git_sha", "short_sha", "binary", "tree", "binary_sha256"} of the pinned reference; HarnessError when the
    store holds none or the binary changed since it was pinned."""
    path = os.path.join(store, MANIFEST)
    if not os.path.exists(path):
        raise HarnessError(f"no reference in {store}: pin an approved release bundle with --set-reference DIR")
    with open(path, encoding="utf-8") as fh:
        manifest = json.load(fh)
    tree = os.path.join(store, BUNDLE)
    binary = os.path.join(tree, BINARY_NAME)
    if not os.access(binary, os.X_OK):
        raise HarnessError(f"reference binary missing or not executable: {binary}")
    actual = binary_sha256(binary)
    if actual != manifest.get("binary_sha256"):
        raise HarnessError(f"reference binary changed since it was pinned: sha256 {actual[:12]}, manifest "
                           f"{str(manifest.get('binary_sha256'))[:12]}; pin it again with --set-reference DIR")
    return {"git_sha": manifest["git_sha"], "short_sha": manifest["git_sha"][:7], "binary": binary, "tree": tree,
            "binary_sha256": actual}


def resolve_sha(sha):
    """The full commit sha of `sha` in this repository; HarnessError when it names no commit."""
    if not sha or not SHA.fullmatch(sha):
        raise HarnessError(f"--reference-sha must be a git commit sha, got {sha!r}")
    proc = subprocess.run(["git", "-C", NEW_ROOT, "rev-parse", "--verify", "--quiet", f"{sha}^{{commit}}"],
                          capture_output=True, text=True)
    if proc.returncode != 0:
        raise HarnessError(f"--reference-sha {sha}: no such commit in {NEW_ROOT}")
    return proc.stdout.strip()


def promote(source, sha, store, log):
    """Copy the bundle at `source` into the store and pin it as the reference. Returns the manifest."""
    source = os.path.abspath(source)
    if not os.path.isdir(source):
        raise HarnessError(f"--set-reference: {source} is not a directory")
    missing = missing_entries(source)
    if missing:
        raise HarnessError(f"--set-reference: {source} is no complete release bundle, missing {', '.join(missing)}")
    if sha is None and os.path.exists(os.path.join(source, "REVISION")):
        with open(os.path.join(source, "REVISION"), encoding="utf-8") as fh:
            sha = fh.read().strip()
    if sha is None:
        raise HarnessError("--set-reference: name the commit the bundle was built from (--reference-sha SHA, or a "
                           "REVISION file in the bundle)")
    full = resolve_sha(sha)
    os.makedirs(store, mode=0o700, exist_ok=True)
    staging = os.path.join(store, BUNDLE + ".new")
    shutil.rmtree(staging, ignore_errors=True)
    shutil.copytree(source, staging, symlinks=True)
    manifest = {"git_sha": full, "binary_sha256": binary_sha256(os.path.join(staging, BINARY_NAME)),
                "source": source, "pinned_at": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}
    if manifest["binary_sha256"] != binary_sha256(os.path.join(source, BINARY_NAME)):
        raise HarnessError("--set-reference: the copied binary differs from the source; nothing pinned")
    current = os.path.join(store, BUNDLE)
    previous = os.path.join(store, BUNDLE + ".previous")
    shutil.rmtree(previous, ignore_errors=True)
    if os.path.exists(current):
        os.rename(current, previous)
    os.rename(staging, current)
    tmp = os.path.join(store, MANIFEST + ".tmp")
    with open(tmp, "w", encoding="utf-8") as fh:
        json.dump(manifest, fh, indent=1)
    os.replace(tmp, os.path.join(store, MANIFEST))
    shutil.rmtree(previous, ignore_errors=True)
    log(f"reference pinned: {full[:12]} binary sha256 {manifest['binary_sha256'][:12]} from {source} into {current}")
    return manifest
