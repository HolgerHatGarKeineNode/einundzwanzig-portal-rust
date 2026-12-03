"""Unit tests for .work/runs rotation."""

import gzip
import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import rotation  # noqa: E402

NOW = 1_800_000_000.0
OLD = NOW - 2 * rotation.LIVE_S


class Plan(unittest.TestCase):
    def test_newest_n_per_mode_kept(self):
        entries = [(f"20261202T0{i}0000Z-write-selftest", OLD, True) for i in range(4)] + \
                  [("20261202T000000Z-selftest", OLD, True), ("20261202T010000Z-selftest", OLD, True)]
        delete, compress = rotation.plan(entries, 2, NOW)
        self.assertEqual(delete, ["20261202T000000Z-write-selftest", "20261202T010000Z-write-selftest"])
        self.assertEqual(compress, ["20261202T000000Z-selftest", "20261202T010000Z-selftest",
                                    "20261202T020000Z-write-selftest", "20261202T030000Z-write-selftest"])

    def test_live_run_untouched_and_not_counted(self):
        entries = [("20261202T000000Z-read", OLD, True), ("20261202T010000Z-read", OLD, True),
                   ("20261202T020000Z-read", NOW - 60, False)]
        delete, compress = rotation.plan(entries, 1, NOW)
        self.assertEqual(delete, ["20261202T000000Z-read"])
        self.assertEqual(compress, ["20261202T010000Z-read"])

    def test_unfinished_but_stale_run_is_rotated(self):
        delete, _ = rotation.plan([("20261202T000000Z-read", OLD, False), ("20261202T010000Z-read", OLD, True)], 1, NOW)
        self.assertEqual(delete, ["20261202T000000Z-read"])

    def test_foreign_names_ignored(self):
        self.assertEqual(rotation.plan([("notes", OLD, True), ("20261202-read", OLD, True)], 1, NOW), ([], []))

    def test_keep_count(self):
        self.assertEqual(rotation.keep_count(None), rotation.DEFAULT_KEEP)
        self.assertEqual(rotation.keep_count("x"), rotation.DEFAULT_KEEP)
        self.assertEqual(rotation.keep_count("0"), 1)
        self.assertEqual(rotation.keep_count("12"), 12)


class Rotate(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="parity-rot-")
        self.addCleanup(shutil.rmtree, self.tmp)

    def make(self, name, files):
        d = os.path.join(self.tmp, name)
        os.makedirs(d)
        for f, data in files.items():
            with open(os.path.join(d, f), "wb") as fh:
                fh.write(data)
        os.utime(d, (OLD, OLD))
        return d

    def test_deletes_old_and_gzips_bulky_files_of_kept(self):
        big = b"x" * (rotation.COMPRESS_MIN_BYTES + 1)
        self.make("20261202T000000Z-write", {"report.json": b"{}"})
        kept = self.make("20261202T010000Z-write", {"report.json": big, "w1-old-a.log": big, "small.log": b"s"})
        deleted, saved = rotation.rotate(self.tmp, 1, NOW)
        self.assertEqual(deleted, 1)
        self.assertGreater(saved, 0)
        self.assertEqual(sorted(os.listdir(self.tmp)), ["20261202T010000Z-write"])
        self.assertEqual(sorted(os.listdir(kept)), ["report.json", "small.log", "w1-old-a.log.gz"])
        with gzip.open(os.path.join(kept, "w1-old-a.log.gz")) as fh:
            self.assertEqual(fh.read(), big)

    def test_missing_dir_is_noop(self):
        self.assertEqual(rotation.rotate(os.path.join(self.tmp, "none"), 1, NOW), (0, 0))


if __name__ == "__main__":
    unittest.main()
