"""Registry answers, checksum check and crate extraction (lib/sources.py)."""

import gzip
import hashlib
import io
import os
import shutil
import tarfile
import tempfile
import unittest

import helpers
from lib import sources


def tar_gz(members):
    """members: (name, bytes | None for a symlink to /etc/passwd)."""
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w") as tar:
        for name, data in members:
            info = tarfile.TarInfo(name)
            if data is None:
                info.type = tarfile.SYMTYPE
                info.linkname = "/etc/passwd"
                tar.addfile(info)
            else:
                info.size = len(data)
                tar.addfile(info, io.BytesIO(data))
    return gzip.compress(raw.getvalue())


class FakeRegistry:
    def __init__(self, data):
        self.data = data

    def crate_bytes(self, name, version):
        return self.data


class NewestStable(unittest.TestCase):
    def test_skips_yanked_and_prereleases(self):
        info = {"versions": [{"num": "0.2.0-alpha.1"}, {"num": "0.1.5", "yanked": True}, {"num": "0.1.4"}, {"num": "0.1.10"}]}
        self.assertEqual(sources.newest_stable(info)["num"], "0.1.10")

    def test_no_usable_version_is_an_error(self):
        with self.assertRaises(sources.SourceError):
            sources.newest_stable({"versions": [{"num": "1.0.0", "yanked": True}]})


class Download(unittest.TestCase):
    def setUp(self):
        self.cache = tempfile.mkdtemp(prefix="upstream-cache-")
        self.addCleanup(shutil.rmtree, self.cache)

    def test_checksum_mismatch_is_refused_and_not_cached(self):
        entry = {"num": "0.1.4", "checksum": "0" * 64}
        with self.assertRaisesRegex(sources.SourceError, "checksum mismatch"):
            sources.fetch_crate(FakeRegistry(b"crate"), "laravel-rust", entry, self.cache)
        self.assertEqual(os.listdir(self.cache), [])

    def test_missing_checksum_is_refused(self):
        with self.assertRaisesRegex(sources.SourceError, "no SHA-256"):
            sources.fetch_crate(FakeRegistry(b"crate"), "laravel-rust", {"num": "0.1.4"}, self.cache)

    def test_matching_checksum_is_cached(self):
        entry = {"num": "0.1.4", "checksum": hashlib.sha256(b"crate").hexdigest()}
        path = sources.fetch_crate(FakeRegistry(b"crate"), "laravel-rust", entry, self.cache)
        with open(path, "rb") as fh:
            self.assertEqual(fh.read(), b"crate")


class Extract(unittest.TestCase):
    def test_only_docs_and_release_notes_inside_the_prefix(self):
        work = tempfile.mkdtemp(prefix="upstream-extract-")
        self.addCleanup(shutil.rmtree, work)
        crate = os.path.join(work, "c.crate")
        with open(crate, "wb") as fh:
            fh.write(tar_gz([
                ("laravel-rust-0.1.4/docs/a.md", b"# A\n"),
                ("laravel-rust-0.1.4/docs/images/x.png", b"png"),
                ("laravel-rust-0.1.4/CHANGELOG.md", b"# Log\n"),
                ("laravel-rust-0.1.4/src/lib.rs", b"code"),
                ("laravel-rust-0.1.4/docs/../../escape.md", b"x"),
                ("other-1.0.0/docs/b.md", b"x"),
                ("laravel-rust-0.1.4/docs/link.md", None),
            ]))
        dest = sources.extract_docs(crate, "laravel-rust", "0.1.4", os.path.join(work, "out"))
        found = sorted(os.path.relpath(os.path.join(d, f), dest) for d, _, fs in os.walk(dest) for f in fs)
        self.assertEqual(found, ["CHANGELOG.md", os.path.join("docs", "a.md")])
        self.assertFalse(os.path.exists(os.path.join(work, "escape.md")))

    def test_crate_without_docs_is_an_error(self):
        work = tempfile.mkdtemp(prefix="upstream-extract-")
        self.addCleanup(shutil.rmtree, work)
        crate = os.path.join(work, "c.crate")
        with open(crate, "wb") as fh:
            fh.write(tar_gz([("laravel-rust-0.1.4/src/lib.rs", b"code")]))
        with self.assertRaises(sources.SourceError):
            sources.extract_docs(crate, "laravel-rust", "0.1.4", os.path.join(work, "out"))


class Fixture(unittest.TestCase):
    def test_overlay_changes_one_page_and_adds_the_changelog(self):
        fixture = sources.FixtureRegistry(helpers.FIXTURE)
        old = fixture._files("laravel-rust", "0.1.3")
        new = fixture._files("laravel-rust", "0.1.4")
        changed = sorted(k for k in set(old) | set(new) if old.get(k) != new.get(k))
        self.assertEqual(changed, ["CHANGELOG.md", "Cargo.toml", "docs/encryption.md"])

    def test_checksums_are_filled_and_stable(self):
        fixture = sources.FixtureRegistry(helpers.FIXTURE)
        first = {v["num"]: v.get("checksum") for v in fixture.crate_info("laravel-rust")["versions"]}
        second = {v["num"]: v.get("checksum") for v in fixture.crate_info("laravel-rust")["versions"]}
        self.assertEqual(first, second)
        self.assertEqual(len(first["0.1.4"]), 64)
        self.assertIsNone(first["0.1.5"])

    def test_fixture_never_reads_the_cargo_registry(self):
        self.assertIsNone(sources.FixtureRegistry(helpers.FIXTURE).local_crate_dir("laravel-rust", "0.1.3"))


if __name__ == "__main__":
    unittest.main()
