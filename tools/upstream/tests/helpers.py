"""Shared paths and a temporary-repository builder for the upstream tool's tests."""

import json
import os
import shutil
import sys
import tempfile

TOOL_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO_ROOT = os.path.dirname(os.path.dirname(TOOL_DIR))
FIXTURE = os.path.join(TOOL_DIR, "tests", "fixtures", "registry")

if TOOL_DIR not in sys.path:
    sys.path.insert(0, TOOL_DIR)

CARGO_TOML = """[package]
name = "app"
version = "0.0.0"

[dependencies]
laravel-rust = {{ version = "{requirement}", features = ["database-postgres"] }}
"""

CARGO_LOCK = """version = 4

[[package]]
name = "laravel-rust"
version = "{version}"

[[package]]
name = "laravel-rust-core"
version = "{core}"
"""

BRIDGES = """framework = "laravel-rust {framework}"
checked_on = "2026-12-06"
scope = ["src/php/"]
audit = ["src/php/a.rs"]

[[bridge]]
id = "a"
paths = ["src/php/a.rs"]
replaces = "spatie/laravel-thing"
gap = "offers no blind index"
docs_checked = ["docs/encryption.md"]
delete_when = "never"
"""


def make_repo(requirement="=0.1.3", version="0.1.3", core=None, npm="0.0.1-beta", framework="0.1.3",
              bridges=None):
    root = tempfile.mkdtemp(prefix="upstream-repo-")
    with open(os.path.join(root, "Cargo.toml"), "w") as fh:
        fh.write(CARGO_TOML.format(requirement=requirement))
    with open(os.path.join(root, "Cargo.lock"), "w") as fh:
        fh.write(CARGO_LOCK.format(version=version, core=core or version))
    with open(os.path.join(root, "package.json"), "w") as fh:
        json.dump({"dependencies": {"@fluxui-dev/react": npm}}, fh)
    os.makedirs(os.path.join(root, "docs"))
    with open(os.path.join(root, "docs", "bridges.toml"), "w") as fh:
        fh.write(bridges if bridges is not None else BRIDGES.format(framework=framework))
    os.makedirs(os.path.join(root, "src", "php"))
    with open(os.path.join(root, "src", "php", "a.rs"), "w") as fh:
        fh.write("// a\n")
    return root


def pinned_repo(version="0.1.3"):
    """This repository's bridge registry and npm pins under a laravel-rust pin the fixture knows.

    The registry fixture serves 0.1.3 and 0.1.4, so runs against it must not depend on the pin the
    app currently builds.
    """
    root = make_repo(requirement=f"={version}", version=version)
    shutil.copy(os.path.join(REPO_ROOT, "docs", "bridges.toml"), os.path.join(root, "docs", "bridges.toml"))
    for name in ("package.json", "package-lock.json"):
        if os.path.exists(os.path.join(REPO_ROOT, name)):
            shutil.copy(os.path.join(REPO_ROOT, name), os.path.join(root, name))
    return root


def copy_fixture():
    target = tempfile.mkdtemp(prefix="upstream-fixture-")
    shutil.copytree(FIXTURE, target, dirs_exist_ok=True)
    return target


def rewrite_json(path, change):
    with open(path) as fh:
        data = json.load(fh)
    change(data)
    with open(path, "w") as fh:
        json.dump(data, fh)
