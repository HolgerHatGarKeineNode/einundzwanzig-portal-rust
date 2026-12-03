"""Unit tests for lib/db.py: the base is never connected to, and a busy base gives a clear error."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

import datetime as dt  # noqa: E402

from lib.db import BASE_BUSY, CLONE_NAME, Db, stale_clones  # noqa: E402
from lib.errors import HarnessError  # noqa: E402

CONFIG = {"DB_HOST": "127.0.0.1", "DB_PORT": "1", "DB_USERNAME": "u", "DB_PASSWORD": "p", "PARITY_BASE_DB": "parity_base"}


class FakeDb(Db):
    """Records SQL instead of running psql; `fail` makes the n-th statement raise."""

    def __init__(self, fail=None, sessions=()):
        super().__init__(CONFIG)
        self.calls, self.fail, self.sessions = [], fail, list(sessions)

    def execute(self, database, sql):
        self.calls.append((database, sql))
        if self.fail and "CREATE DATABASE" in sql:
            raise HarnessError(f"psql on postgres failed: {self.fail}")
        return ""

    def rows(self, database, query):
        self.calls.append((database, query))
        return self.sessions


class BaseIsNeverConnected(unittest.TestCase):
    def test_psql_refuses_the_base_before_starting_a_process(self):
        db = Db({**CONFIG, "DB_PORT": "0"})  # no server needed: the guard fires before psql runs
        with self.assertRaisesRegex(HarnessError, "refusing to connect to parity_base"):
            db.execute("parity_base", "select 1")
        with self.assertRaises(HarnessError):
            db.rows("parity_base", "select 1")

    def test_clone_reads_the_base_only_through_create_database_on_postgres(self):
        db = FakeDb()
        db.clone("parity_run_20261202_000000_a")
        self.assertEqual(db.calls[0], ("postgres", 'CREATE DATABASE "parity_run_20261202_000000_a" TEMPLATE "parity_base"'))
        self.assertNotIn("parity_base", [database for database, _ in db.calls])

    def test_bare_clone_adds_no_harness_fixture(self):
        db = FakeDb()
        db.clone("parity_run_20261202_000000_a", fixtures=False)
        self.assertEqual(len(db.calls), 1)


class BusyBase(unittest.TestCase):
    def test_busy_base_names_pid_and_application_name_only(self):
        db = FakeDb(fail=f'ERROR:  source database "parity_base" {BASE_BUSY}\nDETAIL:  There is 1 other session',
                    sessions=[[4242, "psql"], [4343, "<none>"]])
        with self.assertRaises(HarnessError) as ctx:
            db.clone("parity_run_20261202_000000_a")
        msg = str(ctx.exception)
        self.assertIn("parity_base is busy", msg)
        self.assertIn("pid=4242 application_name=psql, pid=4343 application_name=<none>", msg)
        query = db.calls[-1][1]
        self.assertIn("from pg_stat_activity where datname = 'parity_base'", query)
        self.assertNotRegex(query, r"usename|client_addr|query\b")

    def test_other_create_errors_pass_through_unchanged(self):
        db = FakeDb(fail="ERROR:  permission denied to create database")
        with self.assertRaisesRegex(HarnessError, "permission denied"):
            db.clone("parity_run_20261202_000000_a")


class CloneNames(unittest.TestCase):
    def test_sides_a_b_and_n_are_harness_clones_others_are_not(self):
        for side in "abn":
            self.assertTrue(CLONE_NAME.fullmatch(f"parity_run_20261202_000000_{side}"))
        self.assertIsNone(CLONE_NAME.fullmatch("parity_run_20261202_000000_c"))

    def test_write_scenario_clones_match_and_their_age_counts(self):
        for suffix in ("w1a", "w12b", "w123r"):
            self.assertTrue(CLONE_NAME.fullmatch(f"parity_run_20261202_000000_{suffix}"))
        for suffix in ("w1c", "w1234a", "wa", "w1"):
            self.assertIsNone(CLONE_NAME.fullmatch(f"parity_run_20261202_000000_{suffix}"))
        now = dt.datetime(2026, 12, 4, tzinfo=dt.timezone.utc)
        self.assertEqual(stale_clones(["parity_run_20261202_000000_w3r", "parity_base"], now),
                         ["parity_run_20261202_000000_w3r"])


if __name__ == "__main__":
    unittest.main()
