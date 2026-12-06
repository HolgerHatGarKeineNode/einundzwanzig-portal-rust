"""Where versions and crates come from: crates.io and npm, or a local fixture standing in for both.

Every failure raises SourceError, so `check` exits 1 instead of reporting "up to date" on an
answer it could not read. A downloaded crate must match the SHA-256 crates.io publishes for it.
"""

from __future__ import annotations

import glob
import gzip
import hashlib
import io
import json
import os
import posixpath
import shutil
import tarfile
import tomllib
import urllib.error
import urllib.parse
import urllib.request

from . import versions

USER_AGENT = "einundzwanzig-portal-upstream-check"
TIMEOUT = 30
MAX_CRATE_BYTES = 50 * 1024 * 1024
# What `check` reads from a crate: the bundled docs and the release notes.
TOP_LEVEL_FILES = ("CHANGELOG.md", "UPGRADE.md")


class SourceError(Exception):
    pass


class NetworkRegistry:
    """crates.io (API and static download host) and the npm registry."""

    def __init__(self, timeout: int = TIMEOUT):
        self.timeout = timeout

    def _get(self, url: str, limit: int) -> bytes:
        request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT, "Accept": "application/json, */*"})
        try:
            with urllib.request.urlopen(request, timeout=self.timeout) as response:
                body = response.read(limit + 1)
        except (urllib.error.URLError, OSError) as exc:
            raise SourceError(f"GET {url}: {exc}") from exc
        if len(body) > limit:
            raise SourceError(f"GET {url}: answer larger than {limit} bytes")
        return body

    def _json(self, url: str) -> dict:
        try:
            return json.loads(self._get(url, 20 * 1024 * 1024))
        except json.JSONDecodeError as exc:
            raise SourceError(f"GET {url}: not JSON: {exc}") from exc

    def crate_info(self, name: str) -> dict:
        return self._json(f"https://crates.io/api/v1/crates/{urllib.parse.quote(name)}")

    def npm_info(self, name: str) -> dict:
        return self._json(f"https://registry.npmjs.org/{urllib.parse.quote(name, safe='@')}")

    def crate_bytes(self, name: str, version: str) -> bytes:
        return self._get(f"https://static.crates.io/crates/{name}/{name}-{version}.crate", MAX_CRATE_BYTES)

    def local_crate_dir(self, name: str, version: str) -> str | None:
        return local_crate_dir(name, version)


def local_crate_dir(name: str, version: str) -> str | None:
    """The unpacked crate cargo already downloaded, if any."""
    cargo_home = os.environ.get("CARGO_HOME") or os.path.join(os.path.expanduser("~"), ".cargo")
    for candidate in sorted(glob.glob(os.path.join(cargo_home, "registry", "src", "*", f"{name}-{version}"))):
        if os.path.isdir(os.path.join(candidate, "docs")):
            return candidate
    return None


class FixtureRegistry:
    """A directory that answers like crates.io and npm, for tests and dry runs.

    Layout:
      crates/<name>.json          the crates.io API answer for the crate (checksums may be left out:
                                  they are computed from what this fixture serves)
      crates/<name>-<v>/          an unpacked crate, packed into a .crate on download; a
                                  FIXTURE.toml with `base = "<v0>"` starts from <name>-<v0>/ and
                                  overlays the files present here
      crates/<name>-<v>.crate     a ready .crate, served as it is
      npm/<package>.json          the npm registry answer (scoped: npm/@scope/name.json)
    The local cargo registry is never consulted, so a fixture run sees only the fixture.
    """

    def __init__(self, root: str):
        if not os.path.isdir(root):
            raise SourceError(f"registry fixture {root} is not a directory")
        self.root = root

    def _json(self, *parts: str) -> dict:
        path = os.path.join(self.root, *parts)
        try:
            with open(path, encoding="utf-8") as fh:
                return json.load(fh)
        except (OSError, json.JSONDecodeError) as exc:
            raise SourceError(f"fixture {path}: {exc}") from exc

    def crate_info(self, name: str) -> dict:
        info = self._json("crates", f"{name}.json")
        for version in info.get("versions", []):
            if not version.get("checksum") and self._has_crate(name, version["num"]):
                version["checksum"] = hashlib.sha256(self.crate_bytes(name, version["num"])).hexdigest()
        return info

    def npm_info(self, name: str) -> dict:
        return self._json("npm", *(name + ".json").split("/"))

    def _has_crate(self, name: str, version: str) -> bool:
        base = os.path.join(self.root, "crates", f"{name}-{version}")
        return os.path.isdir(base) or os.path.isfile(base + ".crate")

    def _files(self, name: str, version: str, depth: int = 0) -> dict[str, bytes]:
        directory = os.path.join(self.root, "crates", f"{name}-{version}")
        if not os.path.isdir(directory):
            raise SourceError(f"fixture has no crate {name} {version}")
        files: dict[str, bytes] = {}
        marker = os.path.join(directory, "FIXTURE.toml")
        if os.path.exists(marker):
            if depth > 4:
                raise SourceError(f"fixture {name} {version}: FIXTURE.toml base chain too deep")
            with open(marker, "rb") as fh:
                base = tomllib.load(fh).get("base")
            if base:
                files.update(self._files(name, base, depth + 1))
        for dirpath, _dirs, names in os.walk(directory):
            for filename in names:
                path = os.path.join(dirpath, filename)
                rel = os.path.relpath(path, directory).replace(os.sep, "/")
                if rel == "FIXTURE.toml":
                    continue
                with open(path, "rb") as fh:
                    files[rel] = fh.read()
        return files

    def crate_bytes(self, name: str, version: str) -> bytes:
        ready = os.path.join(self.root, "crates", f"{name}-{version}.crate")
        if os.path.isfile(ready):
            with open(ready, "rb") as fh:
                return fh.read()
        return pack_crate(f"{name}-{version}", self._files(name, version))

    def local_crate_dir(self, name: str, version: str) -> str | None:
        return None


def pack_crate(prefix: str, files: dict[str, bytes]) -> bytes:
    """A deterministic .crate (gzip tar under `<prefix>/`), so fixture checksums are stable."""
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for rel in sorted(files):
            info = tarfile.TarInfo(f"{prefix}/{rel}")
            info.size = len(files[rel])
            info.mtime = 0
            info.mode = 0o644
            tar.addfile(info, io.BytesIO(files[rel]))
    return gzip.compress(raw.getvalue(), mtime=0)


def newest_stable(info: dict) -> dict:
    """The newest non-yanked, non-pre-release version entry of a crates.io answer."""
    candidates = []
    for entry in info.get("versions", []):
        num = entry.get("num", "")
        if entry.get("yanked"):
            continue
        try:
            if versions.is_prerelease(num):
                continue
        except versions.VersionError:
            continue
        candidates.append((versions.parse(num), entry))
    if not candidates:
        max_stable = (info.get("crate") or {}).get("max_stable_version")
        raise SourceError(f"crates.io answer lists no usable version (max_stable_version={max_stable!r})")
    return max(candidates, key=lambda c: c[0])[1]


def version_entry(info: dict, version: str) -> dict:
    for entry in info.get("versions", []):
        if entry.get("num") == version:
            return entry
    raise SourceError(f"crates.io answer has no version {version}")


def fetch_crate(registry, name: str, entry: dict, cache_dir: str) -> str:
    """Download (or reuse) `<name>-<v>.crate` in `cache_dir` and check it against its SHA-256."""
    version = entry["num"]
    checksum = (entry.get("checksum") or "").lower()
    if len(checksum) != 64:
        raise SourceError(f"{name} {version}: the registry gives no SHA-256 checksum, refusing the download")
    os.makedirs(cache_dir, exist_ok=True)
    path = os.path.join(cache_dir, f"{name}-{version}.crate")
    if os.path.exists(path):
        with open(path, "rb") as fh:
            data = fh.read()
        if hashlib.sha256(data).hexdigest() == checksum:
            return path
    data = registry.crate_bytes(name, version)
    actual = hashlib.sha256(data).hexdigest()
    if actual != checksum:
        raise SourceError(f"{name} {version}: checksum mismatch (registry {checksum}, download {actual})")
    with open(path, "wb") as fh:
        fh.write(data)
    return path


def extract_docs(crate_path: str, name: str, version: str, dest_root: str) -> str:
    """Unpack only docs/**/*.md, CHANGELOG.md and UPGRADE.md of a crate into `<dest_root>/<name>-<v>/`.

    Members are written by this function, never by tarfile: anything outside the crate's own
    prefix, any link, device or path with `..` is skipped.
    """
    prefix = f"{name}-{version}/"
    dest = os.path.join(dest_root, f"{name}-{version}")
    if os.path.isdir(dest):
        shutil.rmtree(dest)
    real_dest = os.path.realpath(dest)
    total = 0
    try:
        tar = tarfile.open(crate_path, mode="r:gz")
    except (tarfile.TarError, OSError) as exc:
        raise SourceError(f"{crate_path}: not a gzip tar: {exc}") from exc
    with tar:
        for member in tar:
            if not member.isfile() or not member.name.startswith(prefix):
                continue
            rel = posixpath.normpath(member.name[len(prefix):])
            if rel.startswith("../") or rel.startswith("/") or rel == "..":
                continue
            wanted = rel in TOP_LEVEL_FILES or (rel.startswith("docs/") and rel.endswith(".md"))
            if not wanted:
                continue
            total += member.size
            if total > MAX_CRATE_BYTES:
                raise SourceError(f"{crate_path}: docs larger than {MAX_CRATE_BYTES} bytes")
            target = os.path.realpath(os.path.join(dest, *rel.split("/")))
            if not target.startswith(real_dest + os.sep):
                continue
            os.makedirs(os.path.dirname(target), exist_ok=True)
            source = tar.extractfile(member)
            if source is None:
                continue
            with open(target, "wb") as fh:
                fh.write(source.read())
    if not os.path.isdir(os.path.join(dest, "docs")):
        raise SourceError(f"{crate_path}: no docs/ directory in the crate")
    return dest
