"""Unit tests for run start-up: --new-binary resolution, a side without a runnable binary, the app env, stale clones."""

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
from lib import config as config_mod  # noqa: E402
from lib.servers import new_env, start_app  # noqa: E402


class NewBinary(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.config = {"APP_KEY": "test-only", "CIPHERSWEET_KEY": "test-only", "DB_USERNAME": "u",
                       "DB_PASSWORD": "p", "DB_HOST": "127.0.0.1", "DB_PORT": "1"}

    def start(self, binary):
        return start_app("candidate", 1, self.config, "db", self.tmp.name, binary, self.tmp.name)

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

    def test_relative_path_reaching_start_app_is_an_error(self):
        with self.assertRaises(HarnessError):
            self.start("target/release/einundzwanzig-portal-rust")


class AppEnv(unittest.TestCase):
    """Both sides get parity.env's app settings and nothing from any tree's .env."""

    CONFIG = {"APP_KEY": "test-only", "CIPHERSWEET_KEY": "test-only", "SESSION_LIFETIME": "43200",
              "SESSION_DRIVER": "redis", "DB_USERNAME": "u", "DB_PASSWORD": "p", "DB_HOST": "127.0.0.1",
              "DB_PORT": "1", "PARITY_NEW_ROOT": "/x", "PARITY_REFERENCE_DIR": "/y"}

    def test_parity_env_settings_reach_the_app_and_harness_keys_do_not(self):
        env = new_env(self.CONFIG, "db")
        self.assertEqual((env["APP_KEY"], env["SESSION_LIFETIME"], env["DB_DATABASE"]), ("test-only", "43200", "db"))
        self.assertFalse([k for k in env if k.startswith("PARITY_")])

    def test_stores_and_database_url_are_set_by_the_harness(self):
        env = new_env(self.CONFIG, "db")
        self.assertEqual((env["SESSION_DRIVER"], env["CACHE_STORE"]), ("memory", "memory"))
        self.assertEqual(env["DATABASE_URL"], "postgres://u:p@127.0.0.1:1/db")

    def test_setting_names_mark_credentials_and_never_carry_values(self):
        names = config_mod.app_setting_names(self.CONFIG)
        self.assertIn("APP_KEY (credential)", names)
        self.assertIn("SESSION_LIFETIME", names)
        self.assertNotIn("test-only", " ".join(names))
        self.assertFalse([n for n in names if n.startswith("PARITY_")])

    def test_missing_production_keys_fail_closed_without_printing_values(self):
        with tempfile.TemporaryDirectory() as work:
            with open(os.path.join(work, "parity.env"), "w") as fh:
                fh.write("APP_KEY=secret-value\nDB_PORT=1\n")
            with unittest.mock.patch.object(config_mod, "WORK", work), \
                    self.assertRaisesRegex(HarnessError, "CIPHERSWEET_KEY missing") as ctx:
                config_mod.load_config()
            self.assertNotIn("secret-value", str(ctx.exception))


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
