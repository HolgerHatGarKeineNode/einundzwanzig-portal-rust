"""Harness configuration: .work/parity.env plus the two keys taken from OLD's .env.

Values of OLD's .env are never printed or written; the run report lists key NAMES only.
"""

from __future__ import annotations

import os
import re

from .errors import HarnessError

PARITY_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORK = os.path.join(PARITY_DIR, ".work")
NEW_ROOT = os.path.abspath(os.path.join(PARITY_DIR, "..", ".."))
# Keys the harness takes from OLD's .env at run time; values are never printed or written.
OLD_ENV_KEYS = ("APP_KEY", "CIPHERSWEET_KEY")
CREDENTIAL_KEY = re.compile(r"PASSWORD|SECRET|TOKEN|ACCESS_KEY|_KEY$|_KEY_ID$")


def read_dotenv(path):
    values = {}
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            line = line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, value = line.split("=", 1)
            key, value = key.strip().removeprefix("export ").strip(), value.strip()
            if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
                value = value[1:-1]
            values[key] = value
    return values


def build_app_env(config, database):
    """Env for the app under test: parity.env + two keys from OLD .env + per-clone database.

    Laravel's dotenv never overrides an existing variable, and it always reads
    OLD's .env (APP_ENV=production looks for .env.production, which does not
    exist). So keys set here win; credential-like keys of the dev .env are
    exported empty so they never reach the app; the remaining dev keys (names in
    the run report) still flow in. Blanking ALL of them breaks the app: an empty
    APP_MAINTENANCE_DRIVER beats the config default and every request 500s."""
    old_root = config["PARITY_OLD_ROOT"]
    old_dotenv = read_dotenv(os.path.join(old_root, ".env"))
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": os.path.join(WORK, "home"), "LANG": "C.UTF-8"}
    for key in old_dotenv:
        if CREDENTIAL_KEY.search(key):
            env[key] = ""
    app_settings = {k: v for k, v in config.items() if not k.startswith("PARITY_")}
    env.update(app_settings)
    for key in OLD_ENV_KEYS:
        if not old_dotenv.get(key):
            raise HarnessError(f"{key} missing in OLD .env")
        env[key] = old_dotenv[key]
    env["DB_DATABASE"] = database
    return env


def dotenv_passthrough(config):
    """Names (never values) of OLD .env keys that reach the app unchanged."""
    old_dotenv = read_dotenv(os.path.join(config["PARITY_OLD_ROOT"], ".env"))
    return sorted(k for k in old_dotenv if k not in config and k not in OLD_ENV_KEYS and k != "DB_DATABASE" and not CREDENTIAL_KEY.search(k))


def load_config():
    path = os.path.join(WORK, "parity.env")
    if not os.path.exists(path):
        raise HarnessError(f"missing {path} (run.sh creates it from parity.env.example)")
    config = read_dotenv(path)
    old_root = config.get("PARITY_OLD_ROOT", "../einundzwanzig-portal")
    config["PARITY_OLD_ROOT"] = os.path.normpath(os.path.join(NEW_ROOT, old_root))
    return config
