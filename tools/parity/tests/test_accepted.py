"""Unit tests for the owner-approved deviation list (lib/accepted.py, accepted.json)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib.accepted import Accepted, WriteAccepted  # noqa: E402

PARITY_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def entry(**kw):
    base = {"route": "GET|HEAD api/cities", "where": "body", "path": "$[*].flag", "reason": "r", "approved": "2026-12-01"}
    return {**base, **kw}


class Matching(unittest.TestCase):
    def test_matching_entry_counts_hits(self):
        acc = Accepted([entry()])
        acc.note_request("GET|HEAD api/cities", {})
        self.assertEqual(acc.match("GET|HEAD api/cities", {"where": "body", "path": "$[3].flag"}), 0)
        self.assertIsNone(acc.match("GET|HEAD api/cities", {"where": "body", "path": "$[3].name"}))
        self.assertEqual(acc.hits, [1])
        self.assertEqual(acc.stale(), [])

    def test_exercised_entry_without_hit_is_stale(self):
        acc = Accepted([entry()])
        acc.note_request("GET|HEAD api/cities", {})
        self.assertEqual(len(acc.stale()), 1)
        self.assertEqual(acc.unexercised(), [])

    def test_entry_the_corpus_never_reaches_is_unexercised_not_stale(self):
        acc = Accepted([entry(route="GET|HEAD api/never")])
        acc.note_request("GET|HEAD api/cities", {})
        self.assertEqual(acc.stale(), [])
        self.assertEqual(len(acc.unexercised()), 1)

    def test_when_narrows_by_request_headers(self):
        acc = Accepted([entry(where="status", path="", when={"accept": None, "Authorization": "Bearer *"})])
        d = {"where": "status", "path": ""}
        self.assertIsNone(acc.match("GET|HEAD api/cities", d, {"Accept": "application/json", "Authorization": "Bearer x"}))
        self.assertIsNone(acc.match("GET|HEAD api/cities", d, {}))
        self.assertIsNone(acc.match("GET|HEAD api/cities", d, {"Authorization": "Basic x"}))
        self.assertEqual(acc.match("GET|HEAD api/cities", d, {"Authorization": "Bearer x"}), 0)
        acc.note_request("GET|HEAD api/cities", {"Accept": "application/json"})
        self.assertEqual(acc.exercised, [False])

    def test_left_and_right_pin_the_values(self):
        acc = Accepted([entry(where="status", path="", left=302, right=401)])
        self.assertEqual(acc.match("GET|HEAD api/cities", {"where": "status", "path": "", "left": 302, "right": 401}), 0)
        self.assertIsNone(acc.match("GET|HEAD api/cities", {"where": "status", "path": "", "left": 302, "right": 500}))
        self.assertIsNone(acc.match("GET|HEAD api/cities", {"where": "status", "path": "", "left": 200, "right": 401}))


    def test_wildcard_matches_array_indexes_and_ics_keys_but_not_quoted_json_keys(self):
        acc = Accepted([entry(route="GET|HEAD stream-calendar", path="VEVENT[*].DESCRIPTION")])
        acc.note_request("GET|HEAD stream-calendar", {})
        self.assertEqual(acc.match("GET|HEAD stream-calendar",
                                   {"where": "body", "path": "VEVENT[meetup-event-7@einundzwanzig.space].DESCRIPTION"}), 0)
        self.assertIsNone(acc.match("GET|HEAD stream-calendar",
                                    {"where": "body", "path": "VEVENT[meetup-event-7@einundzwanzig.space].SUMMARY"}))
        acc = Accepted([entry(path="$[*].flag")])
        acc.note_request("GET|HEAD api/cities", {})
        self.assertIsNone(acc.match("GET|HEAD api/cities", {"where": "body", "path": '$["a.b"].flag'}))


class RouteList(unittest.TestCase):
    ROUTES = ["GET|HEAD error/{code}", "GET|HEAD img/{path}"]

    def test_each_glob_needs_its_own_hit(self):
        acc = Accepted([entry(route=self.ROUTES, where="header:x-frame-options", path="", left=None, right=["SAMEORIGIN"])])
        d = {"where": "header:x-frame-options", "path": "", "left": None, "right": ["SAMEORIGIN"]}
        for route in self.ROUTES:
            acc.note_request(route, {})
        self.assertEqual(acc.match("GET|HEAD error/{code}", d), 0)
        self.assertEqual(acc.stale()[0]["stale_routes"], ["GET|HEAD img/{path}"])
        self.assertEqual(acc.match("GET|HEAD img/{path}", d), 0)
        self.assertEqual(acc.stale(), [])
        self.assertIsNone(acc.match("GET|HEAD api/cities", d))

    def test_unexercised_glob_is_not_stale(self):
        acc = Accepted([entry(route=self.ROUTES, where="status", path="")])
        acc.note_request("GET|HEAD error/{code}", {})
        acc.match("GET|HEAD error/{code}", {"where": "status", "path": ""})
        self.assertEqual(acc.stale(), [])
        self.assertEqual(acc.unexercised(), [])

    def test_bad_route_lists_are_rejected(self):
        for bad in ([], ["GET|HEAD a", "GET|HEAD a"], ["GET|HEAD a", ""]):
            with self.assertRaises(ValueError):
                Accepted([entry(route=bad)])


class Schema(unittest.TestCase):
    def test_entry_without_reason_or_approval_is_rejected(self):
        with self.assertRaises(ValueError):
            Accepted([{"route": "x", "where": "body", "path": "$"}])

    def test_unknown_key_is_rejected(self):
        with self.assertRaises(ValueError):
            Accepted([entry(request="typo")])

    def test_approval_must_be_a_date(self):
        with self.assertRaises(ValueError):
            Accepted([entry(approved="yes")])

    def test_committed_file_loads(self):
        Accepted.load(os.path.join(PARITY_DIR, "accepted.json"))


def write_entry(**kw):
    base = {"scenario": "course-events:store-update", "step": "store-foreign-course", "where": "status",
            "left": 201, "right": 403, "reason": "r", "approved": "2026-12-02"}
    return {k: v for k, v in {**base, **kw}.items() if v is not None}


def write_result(*diffs, status="FAIL", scenario="course-events:store-update"):
    return {"id": scenario, "status": status, "differences": list(diffs), "calibration_failures": []}


def status_diff(step="store-foreign-course", left=201, right=403):
    return {"where": f"response:{step}", "part": "status", "kind": "status", "path": "", "detail": "status",
            "left": left, "right": right}


ROW_COUNT = {"where": "db:course_events", "kind": "inserted-count", "key": "", "column": "", "left": 1, "right": 0}


class WriteEntries(unittest.TestCase):
    def test_a_narrowed_status_entry_accepts_that_step_and_the_scenario_passes(self):
        acc = WriteAccepted([write_entry()])
        result = acc.apply(write_result(status_diff()))
        self.assertEqual(("PASS", [], 0), (result["status"], result["differences"], result["accepted"][0]["accepted_entry"]))
        self.assertEqual(([], []), (acc.stale(), acc.unexercised()))

    def test_another_value_or_step_or_scenario_is_not_accepted(self):
        acc = WriteAccepted([write_entry()])
        for diff in (status_diff(right=404), status_diff(step="store"), ROW_COUNT):
            result = acc.apply(write_result(diff))
            self.assertEqual(("FAIL", [diff]), (result["status"], result["differences"]), diff)
        other = acc.apply(write_result(status_diff(), scenario="course-events:other"))
        self.assertEqual("FAIL", other["status"])

    def test_an_entry_without_step_matches_the_differences_own_where_and_kind(self):
        acc = WriteAccepted([write_entry(step=None, where="db:course_events", kind="inserted-count", left=1, right=0)])
        result = acc.apply(write_result(ROW_COUNT, status_diff()))
        self.assertEqual(([status_diff()], "FAIL"), (result["differences"], result["status"]))
        self.assertEqual(1, len(result["accepted"]))

    def test_a_calibration_failure_keeps_the_scenario_failed(self):
        result = write_result(status_diff())
        result["calibration_failures"] = ["old expected 201"]
        self.assertEqual("FAIL", WriteAccepted([write_entry()]).apply(result)["status"])

    def test_a_scenario_that_ran_without_the_difference_makes_the_entry_stale(self):
        acc = WriteAccepted([write_entry(), write_entry(scenario="services:livewire-create")])
        acc.apply(write_result(status="PASS"))
        acc.apply(write_result(status="NOT-IMPLEMENTED", scenario="services:livewire-create"))
        self.assertEqual(["course-events:store-update"], [e["scenario"] for e in acc.stale()])
        self.assertEqual(["services:livewire-create"], [e["scenario"] for e in acc.unexercised()])

    def test_entries_are_validated(self):
        with self.assertRaises(ValueError):
            WriteAccepted([write_entry(reason=None)])
        with self.assertRaises(ValueError):
            WriteAccepted([write_entry(route="GET|HEAD api/x")])
        with self.assertRaises(ValueError):
            WriteAccepted([write_entry(approved="02.12.2026")])

    def test_a_stale_entry_fails_the_write_run(self):
        import contextlib
        import io

        import harness

        class Run:
            mode = "write"

            def write_report(self, report):
                pass

            def emit(self, line):
                print(line)

        for hits, expected in ((False, (1, "result=FAIL")), (True, (0, "result=PASS"))):
            acc = WriteAccepted([write_entry()])
            result = acc.apply(write_result(status_diff()) if hits else write_result(status="PASS"))
            with contextlib.redirect_stdout(io.StringIO()) as out, contextlib.redirect_stderr(io.StringIO()):
                code = harness.write_verdict(Run(), [result], {}, 1.0, acc)
            self.assertEqual(expected, (code, out.getvalue().split()[2]), out.getvalue())
            self.assertIn(f"stale_accepted={0 if hits else 1}", out.getvalue())

    def test_the_shipped_file_loads(self):
        WriteAccepted.load(os.path.join(PARITY_DIR, "accepted.json"))

if __name__ == "__main__":
    unittest.main()
