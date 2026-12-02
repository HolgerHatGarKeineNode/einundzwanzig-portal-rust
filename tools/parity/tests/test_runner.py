"""Unit tests for the route filter (--only) and the run verdict."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib.errors import HarnessError  # noqa: E402
from lib.report import verdict  # noqa: E402
from lib.runner import select_routes  # noqa: E402

CORPUS = [{"id": f"{uri}#{i}", "route": f"GET|HEAD {uri}"} for uri in ("api/meetups", "api/meetup", "api/cities")
          for i in range(2)]
PUBLIC_GET = ["GET|HEAD api/meetups", "GET|HEAD api/meetup", "GET|HEAD api/cities", "GET|HEAD api/countries"]


class Only(unittest.TestCase):
    def test_exact_uri_selects_only_that_route(self):
        requests, public = select_routes(CORPUS, PUBLIC_GET, ["api/meetups", "api/cities"])
        self.assertEqual(sorted({r["route"] for r in requests}), ["GET|HEAD api/cities", "GET|HEAD api/meetups"])
        self.assertEqual(len(requests), 4)
        self.assertEqual(public, ["GET|HEAD api/meetups", "GET|HEAD api/cities"])

    def test_glob_selects_every_matching_uri(self):
        requests, _ = select_routes(CORPUS, PUBLIC_GET, ["api/meetup*"])
        self.assertEqual({r["route"] for r in requests}, {"GET|HEAD api/meetups", "GET|HEAD api/meetup"})

    def test_glob_without_corpus_request_is_an_error(self):
        with self.assertRaises(HarnessError):
            select_routes(CORPUS, PUBLIC_GET, ["api/meetups", "api/citys"])


def pair(status=200, route=None, right_status=None):
    capture = {"status": status}
    return ({"route": route} if route else {}, "id", "/t", capture, {"status": status if right_status is None else right_status})


def report(differences=0):
    return {"differences": [{}] * differences, "accepted": [], "stale_accepted": [], "unexercised_accepted": [],
            "flagged": 0, "info": [], "egress_attempts_in_app_logs": 0}


class Verdict(unittest.TestCase):
    SUMMARY = {"public_get_routes": 4}

    def test_full_run_needs_a_request_per_public_get_route(self):
        self.assertFalse(verdict("read", report(), [pair()] * 3, self.SUMMARY, 1.0)[0])
        self.assertTrue(verdict("read", report(), [pair()] * 4, self.SUMMARY, 1.0)[0])

    def test_filtered_run_needs_only_its_selected_routes_and_says_so(self):
        only = {"globs": ["api/cities"], "routes": 1, "requests": 2, "public_get_routes": 1}
        ok, line = verdict("read", report(), [pair()] * 2, self.SUMMARY, 1.0, only=only)
        self.assertTrue(ok)
        self.assertIn("only=api/cities selected_routes=1", line)
        self.assertIn("public_get_routes=4", line)
        self.assertFalse(verdict("read", report(differences=1), [pair()] * 2, self.SUMMARY, 1.0, only=only)[0])

    def test_filtered_run_with_no_request_fails(self):
        only = {"globs": ["x"], "routes": 0, "requests": 0, "public_get_routes": 0}
        self.assertFalse(verdict("read", report(), [], self.SUMMARY, 1.0, only=only)[0])

    def test_required_route_without_an_exchange_fails_and_is_named(self):
        required = ["GET|HEAD api/a", "GET|HEAD api/b"]
        pairs = [pair(route="GET|HEAD api/a")] * 5
        rep = report()
        ok, line = verdict("read", rep, pairs, self.SUMMARY, 1.0, required_routes=required)
        self.assertFalse(ok)
        self.assertEqual(rep["unsent_routes"], ["GET|HEAD api/b"])
        self.assertIn("unsent_routes=1", line)
        self.assertIn("floor=2", line)
        ok, _ = verdict("read", report(), pairs + [pair(route="GET|HEAD api/b")], self.SUMMARY, 1.0, required_routes=required)
        self.assertTrue(ok)

    def test_a_429_on_either_side_is_counted_per_side_and_fails(self):
        rep = report()
        ok, line = verdict("read", rep, [pair()] * 4 + [pair(200, right_status=429)], self.SUMMARY, 1.0)
        self.assertFalse(ok)
        self.assertEqual(rep["throttled_by_side"], {"left": 0, "right": 1})
        self.assertIn("throttled=1", line)

    def test_mutation_probe_needs_every_kind_planted_and_reported(self):
        from lib.mutation_proxy import KINDS
        ledger = [{"request": f"r{i}", "where": "body", "path": f"$.{k}", "kind": k} for i, k in enumerate(KINDS)]
        rep = {**report(), "differences": [{"request": e["request"], "where": e["where"], "path": e["path"]} for e in ledger]}
        ok, line = verdict("mutation-probe", rep, [pair()] * 4, self.SUMMARY, 1.0, ledger=ledger)
        self.assertTrue(ok, line)
        self.assertIn(f"planted={len(KINDS)}", line)
        rep["differences"] = rep["differences"][1:]
        self.assertFalse(verdict("mutation-probe", rep, [pair()] * 4, self.SUMMARY, 1.0, ledger=ledger)[0])
        short = ledger[:-1]
        rep = {**report(), "differences": [{"request": e["request"], "where": e["where"], "path": e["path"]} for e in short]}
        self.assertFalse(verdict("mutation-probe", rep, [pair()] * 4, self.SUMMARY, 1.0, ledger=short)[0])

    def test_throttled_or_stale_fails(self):
        self.assertFalse(verdict("read", report(), [pair(429)] * 4, self.SUMMARY, 1.0)[0])
        stale = {**report(), "stale_accepted": [{}]}
        self.assertFalse(verdict("read", stale, [pair()] * 4, self.SUMMARY, 1.0)[0])


if __name__ == "__main__":
    unittest.main()
