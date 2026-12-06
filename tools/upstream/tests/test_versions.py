"""SemVer ordering and the pins read from Cargo.toml, Cargo.lock and package.json (lib/versions.py)."""

import json
import os
import shutil
import unittest

import helpers  # noqa: F401  (puts the tool on sys.path)
from lib import versions


class Ordering(unittest.TestCase):
    def test_numeric_not_lexical(self):
        self.assertTrue(versions.is_newer("0.1.10", "0.1.9"))
        self.assertTrue(versions.is_newer("0.2.0", "0.1.99"))
        self.assertFalse(versions.is_newer("0.1.3", "0.1.3"))

    def test_prerelease_sorts_before_release(self):
        self.assertTrue(versions.is_newer("0.0.1", "0.0.1-beta"))
        self.assertTrue(versions.is_newer("0.0.1-beta.2", "0.0.1-beta"))
        self.assertTrue(versions.is_newer("0.0.1-beta.11", "0.0.1-beta.2"))
        self.assertTrue(versions.is_newer("0.0.1-rc", "0.0.1-beta"))
        self.assertFalse(versions.is_newer("0.0.1-alpha", "0.0.1-beta"))

    def test_rejects_non_semver(self):
        for bad in ("1.2", "v1.2.3", ">=0.1, <0.2", ""):
            with self.assertRaises(versions.VersionError):
                versions.parse(bad)

    def test_strip_requirement(self):
        self.assertEqual(versions.strip_requirement("=0.1.3"), "0.1.3")
        self.assertEqual(versions.strip_requirement("^0.0.1-beta"), "0.0.1-beta")
        with self.assertRaises(versions.VersionError):
            versions.strip_requirement(">=0.1")


class Pins(unittest.TestCase):
    def test_this_repository(self):
        pins = versions.read_pins(helpers.REPO_ROOT)
        self.assertTrue(pins.crate_exact)
        self.assertEqual(pins.crate_version, pins.lock_crates["laravel-rust"])
        self.assertIn("laravel-rust-core", pins.lock_crates)
        self.assertTrue(pins.npm_version)

    def test_lock_wins_and_drift_is_noted(self):
        root = helpers.make_repo(requirement="^0.1.2", version="0.1.3", core="0.1.2")
        self.addCleanup(shutil.rmtree, root)
        pins = versions.read_pins(root)
        self.assertEqual(pins.crate_version, "0.1.3")
        self.assertFalse(pins.crate_exact)
        joined = " ".join(pins.notes)
        self.assertIn("not an exact", joined)
        self.assertIn("laravel-rust-core 0.1.2", joined)

    def test_package_lock_wins(self):
        root = helpers.make_repo(npm="^0.0.1-beta")
        self.addCleanup(shutil.rmtree, root)
        with open(os.path.join(root, "package-lock.json"), "w") as fh:
            json.dump({"packages": {"node_modules/@fluxui-dev/react": {"version": "0.0.2"}}}, fh)
        self.assertEqual(versions.read_pins(root).npm_version, "0.0.2")

    def test_missing_dependency_is_an_error(self):
        root = helpers.make_repo()
        self.addCleanup(shutil.rmtree, root)
        with open(os.path.join(root, "package.json"), "w") as fh:
            json.dump({"dependencies": {}}, fh)
        with self.assertRaises(versions.VersionError):
            versions.read_pins(root)

    def test_missing_lock_is_an_error(self):
        root = helpers.make_repo()
        self.addCleanup(shutil.rmtree, root)
        os.remove(os.path.join(root, "Cargo.lock"))
        with self.assertRaises(versions.VersionError):
            versions.read_pins(root)


if __name__ == "__main__":
    unittest.main()
