"""Clone databases of the sanitized dump, one per side, through psql."""

from __future__ import annotations

import datetime as dt
import json
import os
import re
import subprocess

from .errors import HarnessError


CLONE_PREFIX = "parity_run_"
CLONE_NAME = re.compile(r"parity_run_(\d{8}_\d{6})_[ab]")
# A run takes minutes; --keep clones stay this long for inspection before a later run drops them.
STALE_CLONE_AGE = dt.timedelta(hours=24)


def clone_name(stamp: str, side: str) -> str:
    """'20261202T011135Z' -> 'parity_run_20261202_011135_a'."""
    return f"{CLONE_PREFIX}{stamp.lower().replace('t', '_').replace('z', '')}_{side}"


def stale_clones(names, now: dt.datetime, max_age=STALE_CLONE_AGE):
    """Clone databases older than max_age by the UTC stamp in their name; anything else is left alone."""
    stale = []
    for name in names:
        match = CLONE_NAME.fullmatch(name)
        if not match:
            continue
        created = dt.datetime.strptime(match.group(1), "%Y%m%d_%H%M%S").replace(tzinfo=dt.timezone.utc)
        if now - created > max_age:
            stale.append(name)
    return sorted(stale)


class Db:
    def __init__(self, config):
        self.host, self.port = config["DB_HOST"], config["DB_PORT"]
        self.user, self.password = config["DB_USERNAME"], config["DB_PASSWORD"]
        self.base = config["PARITY_BASE_DB"]

    def _psql(self, database, sql):
        env = {"PATH": os.environ["PATH"], "PGPASSWORD": self.password, "PGCONNECT_TIMEOUT": "10"}
        proc = subprocess.run(["psql", "-h", self.host, "-p", self.port, "-U", self.user, "-d", database,
                               "-X", "-At", "-v", "ON_ERROR_STOP=1", "-c", sql],
                              capture_output=True, text=True, env=env, timeout=600)
        if proc.returncode != 0:
            raise HarnessError(f"psql on {database} failed: {proc.stderr.strip()[:500]}")
        return proc.stdout

    def rows(self, database, query):
        out = self._psql(database, f"select coalesce(json_agg(row(t.*)), '[]') from ({query}) t")
        return [list(r.values()) for r in json.loads(out)]

    def execute(self, database, sql):
        return self._psql(database, sql)

    def clone(self, name):
        self.execute("postgres", f'CREATE DATABASE "{name}" TEMPLATE "{self.base}"')
        # Production keeps its cache in Redis, so the dump has no cache tables;
        # CACHE_STORE=database needs them. Same harness fixture on every clone.
        self.execute(name, """
            CREATE TABLE IF NOT EXISTS cache (key varchar(255) PRIMARY KEY, value text NOT NULL, expiration bigint NOT NULL);
            CREATE INDEX IF NOT EXISTS cache_expiration_index ON cache (expiration);
            CREATE TABLE IF NOT EXISTS cache_locks (key varchar(255) PRIMARY KEY, owner varchar(255) NOT NULL, expiration bigint NOT NULL);
            CREATE INDEX IF NOT EXISTS cache_locks_expiration_index ON cache_locks (expiration);
        """)

    def reset_volatile(self, name):
        self.execute(name, "TRUNCATE cache, cache_locks, sessions, jobs")

    def clone_names(self):
        return [r[0] for r in self.rows("postgres", f"select datname from pg_database where datname like '{CLONE_PREFIX}%'")]

    def drop(self, name):
        self.execute("postgres", f'DROP DATABASE IF EXISTS "{name}" WITH (FORCE)')
