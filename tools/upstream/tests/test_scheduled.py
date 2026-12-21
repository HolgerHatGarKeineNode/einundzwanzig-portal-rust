"""`tools/upstream/scheduled`: one notification per finding, errors always, units point at this checkout."""

import contextlib
import io
import os
import shutil
import tempfile
import unittest
from unittest import mock

import helpers
from lib import scheduled

NEW = "new version: laravel-rust 0.1.3 -> 0.1.4\n@fluxui-dev/react 0.0.1-beta up to date\nbridges: 1 possibly replaceable (a)\n"


class Decide(unittest.TestCase):
    def test_first_finding_notifies_and_is_remembered(self):
        kind, state = scheduled.decide(10, NEW, {})
        self.assertEqual(kind, "new")
        self.assertEqual(state["finding"], scheduled.finding_key(NEW))

    def test_same_finding_stays_quiet_even_if_the_rest_of_the_output_changes(self):
        _, state = scheduled.decide(10, NEW, {})
        kind, again = scheduled.decide(10, NEW + "note: something else\n", state)
        self.assertIsNone(kind)
        self.assertEqual(again, state)

    def test_a_newer_release_notifies_again(self):
        _, state = scheduled.decide(10, NEW, {})
        kind, _ = scheduled.decide(10, NEW.replace("0.1.4", "0.1.5"), state)
        self.assertEqual(kind, "new")

    def test_error_always_notifies_and_keeps_the_finding(self):
        _, state = scheduled.decide(10, NEW, {})
        for _ in range(2):
            kind, kept = scheduled.decide(1, "error: registry unreachable", state)
            self.assertEqual(kind, "error")
            self.assertEqual(kept, state)

    def test_up_to_date_is_silent_and_forgets(self):
        kind, state = scheduled.decide(0, "up to date", {"finding": "x"})
        self.assertIsNone(kind)
        self.assertEqual(state, {})

    def test_summary_names_the_release_and_report(self):
        title, body = scheduled.summary("new", 10, NEW, "/r/report-0.1.4.md")
        self.assertEqual(title, "Upstream: laravel-rust 0.1.3 -> 0.1.4")
        self.assertIn("Report: /r/report-0.1.4.md", body)
        self.assertIn("bridges: 1 possibly replaceable (a)", body)


class Units(unittest.TestCase):
    def test_units_run_this_checkout_weekly_and_catch_up(self):
        units = scheduled.render_units("/repo", "/usr/bin/python3")
        service = units[f"{scheduled.UNIT}.service"]
        timer = units[f"{scheduled.UNIT}.timer"]
        self.assertIn("ExecStart=/usr/bin/python3 /repo/tools/upstream/scheduled run", service)
        self.assertIn("WorkingDirectory=/repo", service)
        self.assertIn("OnCalendar=Mon *-*-* 06:00:00", timer)
        self.assertIn("Persistent=true", timer)


class RunAgainstFixture(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.mkdtemp(prefix="upstream-work-")
        self.addCleanup(shutil.rmtree, self.work)

    def run_once(self, root):
        sent = []
        with mock.patch.object(scheduled, "notify", lambda t, b, u: sent.append((t, b, u))), \
                contextlib.redirect_stdout(io.StringIO()):
            code = scheduled.main(["--work-dir", self.work, "run", "--", "--root", root,
                                   "--registry-fixture", helpers.FIXTURE])
        return code, sent

    def test_new_version_notifies_once_then_stays_quiet(self):
        root = helpers.pinned_repo()
        self.addCleanup(shutil.rmtree, root)
        code, sent = self.run_once(root)
        self.assertEqual(code, 0)
        self.assertEqual(len(sent), 1)
        title, body, urgency = sent[0]
        self.assertIn("laravel-rust 0.1.3 -> 0.1.4", title)
        self.assertIn(os.path.join(self.work, "report-0.1.4.md"), body)
        self.assertEqual(urgency, "normal")
        self.assertTrue(os.path.exists(os.path.join(self.work, scheduled.LOG_FILE)))

        code, sent = self.run_once(root)
        self.assertEqual((code, sent), (0, []))

    def test_up_to_date_is_silent(self):
        root = helpers.pinned_repo("0.1.4")
        self.addCleanup(shutil.rmtree, root)
        self.assertEqual(self.run_once(root), (0, []))

    def test_broken_check_fails_the_unit_and_notifies_critically(self):
        root = tempfile.mkdtemp(prefix="upstream-empty-")
        self.addCleanup(shutil.rmtree, root)
        for _ in range(2):
            code, sent = self.run_once(root)
            self.assertEqual(code, 1)
            self.assertEqual(len(sent), 1)
            self.assertEqual(sent[0][2], "critical")


if __name__ == "__main__":
    unittest.main()
