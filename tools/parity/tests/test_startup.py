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
from lib.servers import new_env, start_new  # noqa: E402


class NewBinary(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        old_root = os.path.join(self.tmp.name, "old")
        os.mkdir(old_root)
        with open(os.path.join(old_root, ".env"), "w") as fh:
            fh.write("APP_KEY=test-only\nCIPHERSWEET_KEY=test-only\nSESSION_LIFETIME=120\n")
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


class NewEnvMirrorsOld(unittest.TestCase):
    """NEW's parity-relevant settings come from OLD at run time, never from NEW's own .env."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.old = os.path.join(self.tmp.name, "old")
        os.makedirs(os.path.join(self.old, "config"))
        with open(os.path.join(self.old, "config", "session.php"), "w") as fh:
            fh.write("<?php return ['lifetime' => (int) env('SESSION_LIFETIME', 120), 'expire_on_close' => false];\n")
        self.config = {"PARITY_OLD_ROOT": self.old, "DB_USERNAME": "u", "DB_PASSWORD": "p", "DB_HOST": "127.0.0.1",
                       "DB_PORT": "1"}

    def env_with(self, dotenv):
        with open(os.path.join(self.old, ".env"), "w") as fh:
            fh.write("APP_KEY=test-only\nCIPHERSWEET_KEY=test-only\n" + dotenv)
        return new_env(self.config, "db")

    def test_session_lifetime_is_taken_from_olds_env_file(self):
        self.assertEqual(self.env_with("SESSION_LIFETIME=999999\n")["SESSION_LIFETIME"], "999999")
        self.assertEqual(self.env_with('SESSION_LIFETIME="43200"\n')["SESSION_LIFETIME"], "43200")

    def test_olds_config_default_when_its_env_file_does_not_set_it(self):
        self.assertEqual(self.env_with("")["SESSION_LIFETIME"], "120")
        self.assertEqual(self.env_with("SESSION_LIFETIME=\n")["SESSION_LIFETIME"], "120")

    def test_no_default_anywhere_is_a_harness_error(self):
        os.remove(os.path.join(self.old, "config", "session.php"))
        with self.assertRaises(HarnessError):
            self.env_with("")

    def test_only_the_mirrored_key_comes_from_olds_env_file(self):
        from lib.config import build_app_env
        self.env_with("SESSION_LIFETIME=999999\nSESSION_DRIVER=redis\nAPP_DEBUG=true\nOTHER_SECRET_TOKEN=x\n")
        shared, new = build_app_env(self.config, "db"), new_env(self.config, "db")
        self.assertEqual(set(new) - set(shared), {"DB_CONNECTION", "CACHE_STORE", "SESSION_DRIVER", "DATABASE_URL",
                                                  "SESSION_LIFETIME"})
        self.assertEqual(new["SESSION_DRIVER"], "memory")
        self.assertNotIn("APP_DEBUG", new)
        self.assertEqual(new["OTHER_SECRET_TOKEN"], "")

    def test_the_real_old_checkout_has_a_resolvable_value(self):
        """The default regex must still match OLD's real config/session.php (skipped without the checkout)."""
        from lib.config import NEW_MIRRORED_KEYS, NEW_ROOT
        import re
        old_config = os.path.join(NEW_ROOT, "..", "einundzwanzig-portal", "config", "session.php")
        if not os.path.exists(old_config):
            self.skipTest("no OLD checkout next to this repo")
        with open(old_config, encoding="utf-8") as fh:
            self.assertIsNotNone(re.search(NEW_MIRRORED_KEYS["SESSION_LIFETIME"][1], fh.read()))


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


class BitfestSample(unittest.TestCase):
    def test_index_and_the_first_file_of_each_extension(self):
        with tempfile.TemporaryDirectory() as root:
            for name in ("index.html", "assets/b-2.js", "assets/a-1.js", "assets/deck-9.css", "img/logo.png"):
                os.makedirs(os.path.dirname(os.path.join(root, name)), exist_ok=True)
                open(os.path.join(root, name), "w").close()
            self.assertEqual(harness.bitfest_sample(root),
                             ["assets/a-1.js", "assets/deck-9.css", "img/logo.png", "index.html"])

    def test_missing_deck_samples_nothing(self):
        with tempfile.TemporaryDirectory() as root:
            self.assertEqual(harness.bitfest_sample(os.path.join(root, "bitfest")), [])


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
