"""Harness configuration: .work/parity.env, read at run time.

Every non-PARITY_ key of parity.env is exported to both apps exactly as written there, the credentials
APP_KEY and CIPHERSWEET_KEY included. Their values are never printed or written; the run report lists
key NAMES only.
"""

from __future__ import annotations

import os
import re

from .errors import HarnessError

PARITY_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORK = os.path.join(PARITY_DIR, ".work")
# The tree this harness lives in. The candidate may run from another tree (a worktree): PARITY_NEW_ROOT
# (process env, else .work/parity.env, else this tree); see load_config and new_root().
NEW_ROOT = os.path.abspath(os.path.join(PARITY_DIR, "..", ".."))
BINARY_NAME = "einundzwanzig-portal-rust"
NEW_BINARY_IN_ROOT = os.path.join("target", "release", BINARY_NAME)
# Keys both apps need and that only the operator can provide: the production keys the dump's encrypted
# columns (CipherSweet e-mail, encrypted casts, cookies) were written with.
REQUIRED_KEYS = ("APP_KEY", "CIPHERSWEET_KEY")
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
    """Env for an app under test: parity.env's app settings plus the per-clone database.

    Nothing else reaches the apps: they start from a per-side base directory without a .env
    (storage_roots.app_base), so an untracked .env of whatever tree a binary comes from cannot decide a
    result."""
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": os.path.join(WORK, "home"), "LANG": "C.UTF-8"}
    env.update({k: v for k, v in config.items() if not k.startswith("PARITY_")})
    env["DB_DATABASE"] = database
    return env


def app_setting_names(config):
    """Names (never values) of the parity.env keys the apps receive, credentials marked."""
    return sorted(k + (" (credential)" if CREDENTIAL_KEY.search(k) else "") for k in config if not k.startswith("PARITY_"))


def load_config():
    path = os.path.join(WORK, "parity.env")
    if not os.path.exists(path):
        raise HarnessError(f"missing {path} (run.sh creates it from parity.env.example)")
    config = read_dotenv(path)
    missing = [k for k in REQUIRED_KEYS if not config.get(k)]
    if missing:
        raise HarnessError(f"{', '.join(missing)} missing in {path}: set the production keys the parity dump was "
                           "encrypted with (values are read at run time and never printed)")
    config["PARITY_NEW_ROOT"] = resolve_new_root(os.environ.get("PARITY_NEW_ROOT") or config.get("PARITY_NEW_ROOT"))
    reference = os.environ.get("PARITY_REFERENCE_DIR") or config.get("PARITY_REFERENCE_DIR")
    config["PARITY_REFERENCE_DIR"] = (os.path.normpath(os.path.join(NEW_ROOT, reference)) if reference
                                      else os.path.join(WORK, "reference"))
    return config


def resolve_new_root(value):
    """The candidate's tree: absolute, or relative to this harness's repo root; empty means this tree."""
    root = os.path.normpath(os.path.join(NEW_ROOT, value)) if value else NEW_ROOT
    if not os.path.isdir(root):
        raise HarnessError(f"PARITY_NEW_ROOT is not a directory: {root}")
    return root


def new_root(config):
    return config.get("PARITY_NEW_ROOT") or NEW_ROOT


def default_new_binary(config):
    return os.path.join(new_root(config), NEW_BINARY_IN_ROOT)
