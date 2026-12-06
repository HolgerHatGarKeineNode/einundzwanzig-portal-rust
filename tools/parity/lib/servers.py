"""The apps under test as child processes: the pinned reference bundle and the candidate, each a NEW binary
started from its own per-side base directory (storage_roots.app_base)."""

from __future__ import annotations

import os
import signal
import socket
import subprocess
import time

from .config import build_app_env
from .errors import HarnessError

PORT_REF, PORT_CAND, PORT_REF_B, PORT_PROXY = 8001, 8002, 8011, 8012
START_TIMEOUT_S = 60     # hang guard only
MIGRATE_TIMEOUT_S = 600  # hang guard only


class Server:
    def __init__(self, name, port, argv, cwd, env, log_path):
        self.name, self.port, self.log_path = name, port, log_path
        self.log = open(log_path, "wb")
        try:
            self.proc = subprocess.Popen(argv, cwd=cwd, env=env, stdout=self.log, stderr=subprocess.STDOUT,
                                         stdin=subprocess.DEVNULL, start_new_session=True)
        except OSError:
            self.log.close()
            raise

    def wait_ready(self):
        deadline = time.time() + START_TIMEOUT_S
        while time.time() < deadline:
            if self.proc.poll() is not None:
                raise HarnessError(f"{self.name} exited early (code {self.proc.returncode}), see {self.log_path}")
            try:
                socket.create_connection(("127.0.0.1", self.port), timeout=0.5).close()
                return self
            except OSError:
                time.sleep(0.1)
        raise HarnessError(f"{self.name} not listening on {self.port} after {START_TIMEOUT_S}s")

    def stop(self):
        if self.proc.poll() is None:
            try:
                os.killpg(self.proc.pid, signal.SIGTERM)
                self.proc.wait(timeout=10)
            except (ProcessLookupError, subprocess.TimeoutExpired):
                try:
                    os.killpg(self.proc.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
        self.log.close()


def new_env(config, database):
    """Env for an app: parity.env's settings, its own database URL and in-process stores. Everything a result
    depends on is set here, in the process env."""
    env = build_app_env(config, database)
    # The database cache and session stores expect timestamp columns the PHP-shaped `cache`/`sessions` tables
    # lack, and prod's Redis (owner: sessions live there) is unreachable in the netns: server-side memory stores.
    env.update({"DB_CONNECTION": "postgres", "CACHE_STORE": "memory", "SESSION_DRIVER": "memory",
                "DATABASE_URL": f"postgres://{config['DB_USERNAME']}:{config['DB_PASSWORD']}@{config['DB_HOST']}:{config['DB_PORT']}/{database}"})
    return env


def runnable(binary):
    """False when there is no binary to run (the run then reports NOT-IMPLEMENTED, exit 3)."""
    if not os.path.isabs(binary):
        raise HarnessError(f"binary path must be absolute: {binary}")
    return os.access(binary, os.X_OK)


def start_app(name, port, config, database, run_dir, binary, base, extra_env=None):
    """The app `binary` serving `port` from the base directory `base` (cwd and APP_BASE_PATH); None when the
    binary is not runnable."""
    if not runnable(binary):
        return None
    env = new_env(config, database)
    env.update(extra_env or {})
    env.update({"SERVER_HOST": "127.0.0.1", "SERVER_PORT": str(port)})
    try:
        return Server(name, port, [binary], base, env, os.path.join(run_dir, f"{name}.log"))
    except OSError:
        return None


def empty_cwd(run_dir):
    """An empty directory to run a command in: only what is compiled into the binary counts."""
    cwd = os.path.join(run_dir, "empty-cwd")
    os.makedirs(cwd, mode=0o700, exist_ok=True)
    return cwd


def migrate(config, database, run_dir, binary, log_name):
    """Run `binary migrate --force` against `database`. Returns (exit code, log path); None if not runnable.

    cwd is an empty directory: only the migrations and schema file compiled into the binary count, never a
    database/schema file or .env of whatever tree the binary happens to be started from."""
    if not runnable(binary):
        return None
    log_path = os.path.join(run_dir, log_name)
    with open(log_path, "wb") as log:
        try:
            proc = subprocess.run([binary, "migrate", "--force"], cwd=empty_cwd(run_dir), env=new_env(config, database),
                                  stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, timeout=MIGRATE_TIMEOUT_S)
        except OSError:
            return None
        except subprocess.TimeoutExpired:
            raise HarnessError(f"migrate did not finish within {MIGRATE_TIMEOUT_S}s, see {log_path}") from None
    return proc.returncode, log_path
