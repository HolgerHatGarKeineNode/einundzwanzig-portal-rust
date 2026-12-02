"""Unit tests for run start-up: --new-binary resolution, NEW without a runnable binary, stale clones."""

import datetime as dt
import os
import sys
import tempfile
import unittest
import unittest.mock

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

import harness  # noqa: E402
from lib.db import clone_name, stale_clones  # noqa: E402
from lib.errors import HarnessError  # noqa: E402
from lib.servers import start_new  # noqa: E402


class NewBinary(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        old_root = os.path.join(self.tmp.name, "old")
        os.mkdir(old_root)
        with open(os.path.join(old_root, ".env"), "w") as fh:
            fh.write("APP_KEY=test-only\nCIPHERSWEET_KEY=test-only\n")
        self.config = {"PARITY_OLD_ROOT": old_root, "DB_USERNAME": "u", "DB_PASSWORD": "p",
                       "DB_HOST": "127.0.0.1", "DB_PORT": "1"}

    def start(self, binary):
        return start_new("new", 1, self.config, "db", self.tmp.name, binary)

    def test_relative_path_is_resolved_against_the_callers_cwd_at_parse_time(self):
        cwd = os.getcwd()
        os.chdir(self.tmp.name)
        self.addCleanup(os.chdir, cwd)
        args = harness.parse_args(["--inner", "--read", "--new-binary", "build/portal"])
        self.assertEqual(args.new_binary, os.path.join(os.path.realpath(self.tmp.name), "build", "portal"))

    def test_missing_binary_means_not_implemented(self):
        self.assertIsNone(self.start(os.path.join(self.tmp.name, "missing")))

    def test_binary_that_cannot_be_executed_means_not_implemented(self):
        path = os.path.join(self.tmp.name, "not-an-executable")
        open(path, "w").close()
        os.chmod(path, 0o755)
        self.assertIsNone(self.start(path))

    def test_relative_path_reaching_start_new_is_an_error(self):
        with self.assertRaises(HarnessError):
            self.start("target/release/einundzwanzig-portal-rust")


class Modes(unittest.TestCase):
    def mode(self, *argv):
        return harness.mode_of(harness.parse_args(["--inner", *argv]))

    def test_each_flag_selects_its_mode(self):
        self.assertEqual(self.mode(), "read")
        self.assertEqual(self.mode("--schema"), "schema")
        self.assertEqual(self.mode("--schema-selftest"), "schema-selftest")
        self.assertEqual(self.mode("--schema-mutation-probe"), "schema-mutation-probe")
        self.assertEqual(self.mode("--scenario", "compat-sanctum"), "compat-sanctum")
        self.assertEqual(self.mode("--mutation-probe"), "mutation-probe")

    def test_modes_are_exclusive_and_scenarios_are_a_closed_list(self):
        with open(os.devnull, "w") as devnull, unittest.mock.patch("sys.stderr", devnull):
            for argv in (["--schema", "--read"], ["--schema", "--scenario", "compat-sanctum"], ["--scenario", "nope"]):
                with self.assertRaises(SystemExit, msg=argv):
                    harness.parse_args(["--inner", *argv])


class StaleClones(unittest.TestCase):
    NOW = dt.datetime(2026, 12, 2, 12, 0, 0, tzinfo=dt.timezone.utc)

    def test_name_matches_the_run_stamp(self):
        self.assertEqual(clone_name("20261202T011135Z", "b"), "parity_run_20261202_011135_b")

    def test_only_clones_older_than_the_age_guard_are_selected(self):
        names = ["parity_run_20261201_115959_a", "parity_run_20261201_115959_b",  # 24 h + 1 s
                 "parity_run_20261201_120000_a",                                  # exactly 24 h
                 "parity_run_20261202_115000_a",                                  # running now
                 "parity_run_20261201_115959_n",                                  # --schema, 24 h + 1 s
                 "parity_base", "parity_run_x_a", "parity_run_20261101_000000_c"]
        self.assertEqual(stale_clones(names, self.NOW),
                         ["parity_run_20261201_115959_a", "parity_run_20261201_115959_b",
                          "parity_run_20261201_115959_n"])


if __name__ == "__main__":
    unittest.main()
