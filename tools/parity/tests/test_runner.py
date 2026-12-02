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


def pair(status=200):
    capture = {"status": status}
    return ({}, "id", "/t", capture, dict(capture))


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

    def test_throttled_or_stale_fails(self):
        self.assertFalse(verdict("read", report(), [pair(429)] * 4, self.SUMMARY, 1.0)[0])
        stale = {**report(), "stale_accepted": [{}]}
        self.assertFalse(verdict("read", stale, [pair()] * 4, self.SUMMARY, 1.0)[0])


if __name__ == "__main__":
    unittest.main()
