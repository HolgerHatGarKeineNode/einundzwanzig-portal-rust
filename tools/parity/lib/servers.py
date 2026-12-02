"""The apps under test as child processes: OLD via `php artisan serve`, NEW as its release binary."""

from __future__ import annotations

import os
import signal
import socket
import subprocess
import time

from .config import NEW_ROOT, build_app_env
from .errors import HarnessError

PORT_OLD, PORT_NEW, PORT_OLD_B, PORT_PROXY = 8001, 8002, 8011, 8012
START_TIMEOUT_S = 60     # hang guard only
DEFAULT_NEW_BINARY = os.path.join(NEW_ROOT, "target", "release", "einundzwanzig-portal-rust")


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


def start_old(name, port, config, database, run_dir):
    env = build_app_env(config, database)
    argv = ["php", "artisan", "serve", "--host=127.0.0.1", f"--port={port}", "--no-reload", "--tries=0"]
    return Server(name, port, argv, config["PARITY_OLD_ROOT"], env, os.path.join(run_dir, f"{name}.log"))


def start_new(name, port, config, database, run_dir, binary=DEFAULT_NEW_BINARY):
    """None when there is no runnable binary (the read run then reports NOT-IMPLEMENTED, exit 3).

    `binary` must be absolute: the process starts with cwd=NEW_ROOT, not the caller's cwd."""
    if not os.path.isabs(binary):
        raise HarnessError(f"NEW binary path must be absolute: {binary}")
    if not os.access(binary, os.X_OK):
        return None
    env = build_app_env(config, database)
    # NEW's database cache and session stores expect timestamp columns the PHP-shaped `cache`/`sessions` tables
    # lack, and prod's Redis (owner: sessions live there) is unreachable in the netns: server-side memory stores.
    env.update({"SERVER_HOST": "127.0.0.1", "SERVER_PORT": str(port), "DB_CONNECTION": "postgres",
                "CACHE_STORE": "memory", "SESSION_DRIVER": "memory",
                "DATABASE_URL": f"postgres://{config['DB_USERNAME']}:{config['DB_PASSWORD']}@{config['DB_HOST']}:{config['DB_PORT']}/{database}"})
    try:
        return Server(name, port, [binary], NEW_ROOT, env, os.path.join(run_dir, f"{name}.log"))
    except OSError:
        return None
