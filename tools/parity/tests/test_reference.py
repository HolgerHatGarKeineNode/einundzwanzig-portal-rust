"""Unit tests for the reference store: pinning a bundle, and refusing a missing, incomplete or changed one."""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import reference  # noqa: E402
from lib.config import BINARY_NAME, NEW_ROOT  # noqa: E402
from lib.errors import HarnessError  # noqa: E402


def head_sha():
    return subprocess.run(["git", "-C", NEW_ROOT, "rev-parse", "HEAD"], capture_output=True, text=True,
                          check=True).stdout.strip()


class Store(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="parity-test-")
        self.addCleanup(shutil.rmtree, self.tmp)
        self.bundle = os.path.join(self.tmp, "bundle-src")
        for entry in reference.BUNDLE_ENTRIES:
            os.makedirs(os.path.join(self.bundle, os.path.dirname(entry)), exist_ok=True)
            if entry == BINARY_NAME:
                with open(os.path.join(self.bundle, entry), "w") as fh:
                    fh.write("#!/bin/sh\n")
                os.chmod(os.path.join(self.bundle, entry), 0o755)
            else:
                os.makedirs(os.path.join(self.bundle, entry))
        self.store = os.path.join(self.tmp, "store")

    def pin(self, sha=None):
        return reference.promote(self.bundle, sha or head_sha(), self.store, lambda _line: None)

    def test_no_reference_pinned_is_a_harness_error(self):
        with self.assertRaisesRegex(HarnessError, "--set-reference"):
            reference.load(self.store)

    def test_pinned_bundle_loads_with_its_sha_and_binary_hash(self):
        manifest = self.pin()
        ref = reference.load(self.store)
        self.assertEqual(ref["git_sha"], head_sha())
        self.assertEqual(ref["short_sha"], head_sha()[:7])
        self.assertEqual(ref["binary_sha256"], manifest["binary_sha256"])
        self.assertEqual(ref["tree"], os.path.join(self.store, reference.BUNDLE))
        self.assertTrue(os.path.isfile(os.path.join(self.bundle, BINARY_NAME)), "the source is only read")

    def test_a_binary_changed_after_pinning_is_refused(self):
        self.pin()
        with open(os.path.join(self.store, reference.BUNDLE, BINARY_NAME), "a") as fh:
            fh.write("# changed\n")
        with self.assertRaisesRegex(HarnessError, "changed since it was pinned"):
            reference.load(self.store)

    def test_an_incomplete_bundle_is_not_pinned(self):
        shutil.rmtree(os.path.join(self.bundle, "public", "build"))
        with self.assertRaisesRegex(HarnessError, "missing public/build"):
            self.pin()
        self.assertFalse(os.path.exists(os.path.join(self.store, reference.MANIFEST)))

    def test_the_sha_must_name_a_commit_of_this_repository(self):
        for sha in ("not-a-sha", "0" * 40):
            with self.subTest(sha=sha), self.assertRaises(HarnessError):
                self.pin(sha)
        self.assertFalse(os.path.exists(os.path.join(self.store, reference.MANIFEST)))

    def test_the_store_is_gitignored(self):
        default = os.path.join(NEW_ROOT, "tools", "parity", ".work", "reference", reference.MANIFEST)
        proc = subprocess.run(["git", "-C", NEW_ROOT, "check-ignore", "-q", default])
        self.assertEqual(proc.returncode, 0, f"{default} is not ignored")


if __name__ == "__main__":
    unittest.main()
