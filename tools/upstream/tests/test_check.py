"""`tools/upstream/check` end to end against the registry fixture: never touches the network."""

import contextlib
import io
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

import helpers
from lib import check


def run_check(*argv):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = check.main(list(argv))
    return code, out.getvalue(), err.getvalue()


class AgainstFixture(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.mkdtemp(prefix="upstream-work-")
        self.addCleanup(shutil.rmtree, self.work)
        self.root = helpers.pinned_repo()
        self.addCleanup(shutil.rmtree, self.root)

    def test_new_version_report(self):
        code, out, err = run_check("--root", self.root, "--registry-fixture", helpers.FIXTURE,
                                   "--work-dir", self.work)
        self.assertEqual(code, check.EXIT_NEW_VERSION, err)
        self.assertIn("new version: laravel-rust 0.1.3 -> 0.1.4", out)
        self.assertIn("docs pages changed: 1 (docs/encryption.md)", out)
        self.assertIn("possibly replaceable (ciphersweet)", out)
        with open(os.path.join(self.work, "report-0.1.4.md"), encoding="utf-8") as fh:
            report = fh.read()
        self.assertIn("# Upstream harvest: laravel-rust 0.1.3 → 0.1.4", report)
        self.assertIn("### CHANGELOG.md (added lines)", report)
        self.assertIn("| docs/encryption.md | changed | added: blind-indexes |", report)
        self.assertIn("#### `ciphersweet`", report)
        self.assertIn("`blind index` in docs/encryption.md#blind-indexes", report)
        self.assertIn("### 1. Pin bump", report)
        self.assertIn("### 2. Bridge `ciphersweet`", report)
        for part in ("Files of the bridge:", "Docs pages the bridge was checked against", "DoD:",
                     "bridges.toml: the `ciphersweet` entry removed", "No behaviour change unless the owner"):
            self.assertIn(part, report)
        # Bridges no added text names stay unchanged.
        self.assertNotIn("#### `sanctum-guard`", report)

    def test_report_path_option_and_env_fixture(self):
        report = os.path.join(self.work, "r.md")
        env = dict(os.environ, UPSTREAM_REGISTRY_FIXTURE=helpers.FIXTURE)
        proc = subprocess.run([sys.executable, os.path.join(helpers.TOOL_DIR, "check"), "--root", self.root,
                               "--work-dir", self.work, "--report", report], env=env, capture_output=True, text=True)
        self.assertEqual(proc.returncode, 10, proc.stderr)
        self.assertTrue(os.path.exists(report))

    def test_upgrade_guide_inside_the_docs_counts_as_release_notes(self):
        fixture = helpers.copy_fixture()
        self.addCleanup(shutil.rmtree, fixture)
        with open(os.path.join(fixture, "crates", "laravel-rust-0.1.4", "docs", "upgrade.md"), "w") as fh:
            fh.write('# Upgrade guide\n\n<a name="v0-1-4"></a>\n## v0.1.4\n\n- `migrations!` moved to module level.\n')
        code, out, err = run_check("--root", self.root, "--registry-fixture", fixture, "--work-dir", self.work)
        self.assertEqual(code, check.EXIT_NEW_VERSION, err)
        self.assertIn("docs/upgrade.md +", out)
        with open(os.path.join(self.work, "report-0.1.4.md"), encoding="utf-8") as fh:
            report = fh.read()
        self.assertIn("### docs/upgrade.md (added lines)", report)
        self.assertIn("- `migrations!` moved to module level.", report)

    def test_up_to_date(self):
        fixture = helpers.copy_fixture()
        self.addCleanup(shutil.rmtree, fixture)
        helpers.rewrite_json(os.path.join(fixture, "crates", "laravel-rust.json"),
                             lambda d: d["versions"].__setitem__(slice(None), [v for v in d["versions"] if v["num"] != "0.1.4"]))
        code, out, _ = run_check("--root", self.root, "--registry-fixture", fixture, "--work-dir", self.work)
        self.assertEqual(code, check.EXIT_UP_TO_DATE)
        self.assertIn("up to date (laravel-rust 0.1.3, @fluxui-dev/react 0.0.1-beta)", out)
        self.assertEqual([f for f in os.listdir(self.work) if f.startswith("report-")], [])

    def test_newer_npm_package_alone(self):
        fixture = helpers.copy_fixture()
        self.addCleanup(shutil.rmtree, fixture)
        helpers.rewrite_json(os.path.join(fixture, "crates", "laravel-rust.json"),
                             lambda d: d["versions"].__setitem__(slice(None), [v for v in d["versions"] if v["num"] != "0.1.4"]))
        helpers.rewrite_json(os.path.join(fixture, "npm", "@fluxui-dev", "react.json"),
                             lambda d: d["dist-tags"].__setitem__("latest", "0.0.1"))
        code, out, _ = run_check("--root", self.root, "--registry-fixture", fixture, "--work-dir", self.work)
        self.assertEqual(code, check.EXIT_NEW_VERSION)
        self.assertIn("new version: @fluxui-dev/react 0.0.1-beta -> 0.0.1", out)
        with open(os.path.join(self.work, "report-fluxui-0.0.1.md"), encoding="utf-8") as fh:
            self.assertIn("### @fluxui-dev/react", fh.read())

    def test_unreadable_answers_are_errors_not_up_to_date(self):
        fixture = helpers.copy_fixture()
        self.addCleanup(shutil.rmtree, fixture)
        helpers.rewrite_json(os.path.join(fixture, "npm", "@fluxui-dev", "react.json"), lambda d: d.pop("dist-tags"))
        code, out, err = run_check("--root", self.root, "--registry-fixture", fixture, "--work-dir", self.work)
        self.assertEqual(code, check.EXIT_ERROR)
        self.assertIn("dist-tags.latest", err)
        self.assertNotIn("up to date", out)

        code, _, err = run_check("--root", self.root, "--registry-fixture", os.path.join(fixture, "nope"),
                                 "--work-dir", self.work)
        self.assertEqual(code, check.EXIT_ERROR)

    def test_tampered_crate_is_refused(self):
        fixture = helpers.copy_fixture()
        self.addCleanup(shutil.rmtree, fixture)
        helpers.rewrite_json(os.path.join(fixture, "crates", "laravel-rust.json"),
                             lambda d: [v.__setitem__("checksum", "ab" * 32) for v in d["versions"] if v["num"] == "0.1.4"])
        code, _, err = run_check("--root", self.root, "--registry-fixture", fixture, "--work-dir", self.work)
        self.assertEqual(code, check.EXIT_ERROR)
        self.assertIn("checksum mismatch", err)

    def test_framework_header_mismatch_is_noted(self):
        root = helpers.make_repo(framework="0.1.2")
        self.addCleanup(shutil.rmtree, root)
        code, out, err = run_check("--root", root, "--registry-fixture", helpers.FIXTURE, "--work-dir", self.work)
        self.assertEqual(code, check.EXIT_NEW_VERSION, err)
        self.assertIn('bridges.toml says framework = "laravel-rust 0.1.2"', out)
        self.assertIn("possibly replaceable (a)", out)


if __name__ == "__main__":
    unittest.main()
