"""The apps under test as child processes: OLD via `php artisan serve`, NEW as its release binary."""

from __future__ import annotations

import os
import signal
import socket
import subprocess
import time

from .config import NEW_BINARY_IN_ROOT, NEW_ROOT, build_app_env, mirrored_for_new, new_root
from .errors import HarnessError

PORT_OLD, PORT_NEW, PORT_OLD_B, PORT_PROXY = 8001, 8002, 8011, 8012
START_TIMEOUT_S = 60     # hang guard only
MIGRATE_TIMEOUT_S = 600  # hang guard only
DEFAULT_NEW_BINARY = os.path.join(NEW_ROOT, NEW_BINARY_IN_ROOT)  # without PARITY_NEW_ROOT; see config.default_new_binary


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


def start_old(name, port, config, database, run_dir, extra_env=None):
    env = build_app_env(config, database)
    env.update(extra_env or {})
    argv = ["php", "artisan", "serve", "--host=127.0.0.1", f"--port={port}", "--no-reload", "--tries=0"]
    return Server(name, port, argv, config["PARITY_OLD_ROOT"], env, os.path.join(run_dir, f"{name}.log"))


def new_env(config, database):
    """Env for NEW: the shared app env, OLD's parity-relevant settings (config.NEW_MIRRORED_KEYS), its own
    database URL and in-process stores. Everything parity depends on is set here, in the process env, so
    NEW's untracked .env cannot change a result (process env wins over .env)."""
    env = build_app_env(config, database)
    env.update(mirrored_for_new(config))
    # NEW's database cache and session stores expect timestamp columns the PHP-shaped `cache`/`sessions` tables
    # lack, and prod's Redis (owner: sessions live there) is unreachable in the netns: server-side memory stores.
    env.update({"DB_CONNECTION": "postgres", "CACHE_STORE": "memory", "SESSION_DRIVER": "memory",
                "DATABASE_URL": f"postgres://{config['DB_USERNAME']}:{config['DB_PASSWORD']}@{config['DB_HOST']}:{config['DB_PORT']}/{database}"})
    return env


def runnable(binary):
    """False when there is no binary to run (the run then reports NOT-IMPLEMENTED, exit 3)."""
    if not os.path.isabs(binary):
        raise HarnessError(f"NEW binary path must be absolute: {binary}")
    return os.access(binary, os.X_OK)


def start_new(name, port, config, database, run_dir, binary=DEFAULT_NEW_BINARY, extra_env=None, cwd=None):
    """None when there is no runnable binary (the read run then reports NOT-IMPLEMENTED, exit 3).

    `binary` must be absolute: the process starts in `cwd` (default: NEW's tree, PARITY_NEW_ROOT), not the
    caller's cwd."""
    if not runnable(binary):
        return None
    env = new_env(config, database)
    env.update(extra_env or {})
    env.update({"SERVER_HOST": "127.0.0.1", "SERVER_PORT": str(port)})
    try:
        return Server(name, port, [binary], cwd or new_root(config), env, os.path.join(run_dir, f"{name}.log"))
    except OSError:
        return None


def migrate_new(config, database, run_dir, binary, log_name="new-migrate.log"):
    """Run NEW's `migrate --force` against an empty database. Returns (exit code, log path); None if not runnable.

    cwd is an empty directory: only the migrations and schema file compiled into the binary count, never a
    database/schema file or .env of whatever tree the binary happens to be started from."""
    if not runnable(binary):
        return None
    cwd = os.path.join(run_dir, "new-migrate-cwd")
    os.makedirs(cwd, mode=0o700, exist_ok=True)
    log_path = os.path.join(run_dir, log_name)
    with open(log_path, "wb") as log:
        try:
            proc = subprocess.run([binary, "migrate", "--force"], cwd=cwd, env=new_env(config, database),
                                  stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, timeout=MIGRATE_TIMEOUT_S)
        except OSError:
            return None
        except subprocess.TimeoutExpired:
            raise HarnessError(f"NEW migrate did not finish within {MIGRATE_TIMEOUT_S}s, see {log_path}") from None
    return proc.returncode, log_path
