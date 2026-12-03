"""Harness configuration: .work/parity.env plus the two keys taken from OLD's .env.

Values of OLD's .env are never printed or written; the run report lists key NAMES only.
"""

from __future__ import annotations

import os
import re

from .errors import HarnessError

PARITY_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORK = os.path.join(PARITY_DIR, ".work")
# The tree this harness lives in. NEW itself may run from another tree (a worktree): PARITY_NEW_ROOT
# (process env, else .work/parity.env, else this tree); see load_config and new_root().
NEW_ROOT = os.path.abspath(os.path.join(PARITY_DIR, "..", ".."))
NEW_BINARY_IN_ROOT = os.path.join("target", "release", "einundzwanzig-portal-rust")
# Keys the harness takes from OLD's .env at run time; values are never printed or written.
OLD_ENV_KEYS = ("APP_KEY", "CIPHERSWEET_KEY")
# OLD settings NEW must run with for parity, mirrored from OLD's .env into NEW's process env at run time.
# NEW's own .env (untracked, per machine) must not decide a parity result: a variable set in the process
# wins over .env (laravel-rust-core 0.1.3 src/config/env.rs, Env::from_process: "A variable already set
# in the process takes precedence over `.env`."). Each key maps to the config file and the regex of OLD's
# own default, used when OLD's .env does not set the key (OLD then runs on that default).
NEW_MIRRORED_KEYS = {
    # OLD config/session.php: 'lifetime' => (int) env('SESSION_LIFETIME', 120). Session and XSRF cookie Max-Age.
    "SESSION_LIFETIME": ("config/session.php", r"env\(\s*'SESSION_LIFETIME'\s*,\s*(\d+)\s*\)"),
}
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


def mirrored_for_new(config):
    """{key: value} of NEW_MIRRORED_KEYS as OLD runs them: OLD's .env, else OLD's config default.

    Reads only these keys; values are never printed or written (the report lists the names)."""
    old_root = config["PARITY_OLD_ROOT"]
    old_dotenv = read_dotenv(os.path.join(old_root, ".env"))
    out = {}
    for key, (config_file, default_re) in NEW_MIRRORED_KEYS.items():
        if old_dotenv.get(key, "") != "":
            out[key] = old_dotenv[key]
            continue
        try:
            with open(os.path.join(old_root, config_file), encoding="utf-8") as fh:
                found = re.search(default_re, fh.read())
        except OSError:
            found = None
        if not found:
            raise HarnessError(f"{key}: not in OLD .env and no default found in OLD {config_file}")
        out[key] = found.group(1)
    return out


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
    config["PARITY_NEW_ROOT"] = resolve_new_root(os.environ.get("PARITY_NEW_ROOT") or config.get("PARITY_NEW_ROOT"))
    return config


def resolve_new_root(value):
    """NEW's tree: absolute, or relative to this harness's repo root; empty means this tree."""
    root = os.path.normpath(os.path.join(NEW_ROOT, value)) if value else NEW_ROOT
    if not os.path.isdir(root):
        raise HarnessError(f"PARITY_NEW_ROOT is not a directory: {root}")
    return root


def new_root(config):
    return config.get("PARITY_NEW_ROOT") or NEW_ROOT


def default_new_binary(config):
    return os.path.join(new_root(config), NEW_BINARY_IN_ROOT)
