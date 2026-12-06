"""`tools/upstream/registry-check` (lib/registry_check.py)."""

import contextlib
import io
import os
import shutil
import tempfile
import unittest
from unittest import mock

import helpers
from lib import registry, registry_check


def run(*argv, cargo_home=None):
    out = io.StringIO()
    env = {"CARGO_HOME": cargo_home} if cargo_home else {}
    with contextlib.redirect_stdout(out), mock.patch.dict(os.environ, env):
        code = registry_check.main(list(argv))
    return code, out.getvalue()


class RegistryCheck(unittest.TestCase):
    def setUp(self):
        self.empty_cargo = tempfile.mkdtemp(prefix="upstream-cargo-")
        self.addCleanup(shutil.rmtree, self.empty_cargo)

    def test_this_repository_passes(self):
        code, out = run("--root", helpers.REPO_ROOT, cargo_home=self.empty_cargo)
        self.assertEqual(code, 0, out)
        self.assertIn("result=PASS", out)
        self.assertIn("docs_checked: SKIPPED", out)

    def test_uncovered_file_fails_with_its_name(self):
        root = helpers.make_repo()
        self.addCleanup(shutil.rmtree, root)
        open(os.path.join(root, "src", "php", "new.rs"), "w").close()
        code, out = run("--root", root, cargo_home=self.empty_cargo)
        self.assertEqual(code, 1)
        self.assertIn("FAIL uncovered: src/php/new.rs", out)

    def test_framework_header_must_match_the_lock(self):
        root = helpers.make_repo(framework="0.1.2")
        self.addCleanup(shutil.rmtree, root)
        code, out = run("--root", root, cargo_home=self.empty_cargo)
        self.assertEqual(code, 1)
        self.assertIn("FAIL framework", out)

    def test_docs_checked_pages_and_anchors(self):
        crate = tempfile.mkdtemp(prefix="upstream-docs-")
        self.addCleanup(shutil.rmtree, crate)
        os.makedirs(os.path.join(crate, "docs"))
        with open(os.path.join(crate, "docs", "a.md"), "w") as fh:
            fh.write('# A\n<a name="known"></a>\n## Known\n')
        reg = registry.Registry("p", "laravel-rust 0.1.3", "", [], [], [], [
            registry.Bridge("b", ["x"], "r", "g", ["docs/a.md#known", "docs/a.md#gone", "docs/missing.md"], "d")])
        checked, problems = registry_check.docs_problems(reg, crate)
        self.assertEqual(checked, 3)
        self.assertEqual(problems, ["b: docs/a.md#gone: no such section", "b: docs/missing.md: no such page"])

    def test_docs_option_reports_missing_section(self):
        root = helpers.make_repo()
        self.addCleanup(shutil.rmtree, root)
        code, out = run("--root", root, "--docs", os.path.join(helpers.FIXTURE, "crates", "laravel-rust-0.1.3"),
                        cargo_home=self.empty_cargo)
        self.assertEqual(code, 0, out)
        self.assertIn("docs_checked: 1 targets", out)


if __name__ == "__main__":
    unittest.main()
