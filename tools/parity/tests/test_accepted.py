"""Unit tests for the owner-approved deviation list (lib/accepted.py, accepted.json)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import diff  # noqa: E402
from lib.accepted import Accepted  # noqa: E402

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


class ApiUserWithoutAcceptDecision(unittest.TestCase):
    """accepted.json entries of 2026-12-02 against the response pair measured that day (headers
    copied from the probe; OLD's body is the RedirectResponse template of einundzwanzig-portal
    vendor/symfony/http-foundation/RedirectResponse.php, v8.1.6, for this URL), run through the real diff engine."""

    ROUTE = "GET|HEAD api/user"
    NO_ACCEPT_BAD_TOKEN = {"Authorization": "Bearer 1|parityinvalidtoken"}
    OLD = {"status": 302, "request_host": "portal.test", "t0": 0.0, "t1": 0.1, "headers": [
        ["Host", "portal.test"], ["Connection", "close"], ["X-Powered-By", "PHP/8.5.12"],
        ["Cache-Control", "no-cache, private"], ["Date", "Wed, 02 Dec 2026 01:55:33 GMT"],
        ["Location", "https://portal.test/login"], ["Content-Type", "text/html; charset=utf-8"],
        ["Access-Control-Allow-Origin", "*"]],
        "body": (b'<!DOCTYPE html>\n<html>\n    <head>\n        <meta charset="UTF-8" />\n'
                 b'        <meta http-equiv="refresh" content="0;url=\'https://portal.test/login\'" />\n\n'
                 b'        <title>Redirecting to https://portal.test/login</title>\n    </head>\n    <body>\n'
                 b'        Redirecting to <a href="https://portal.test/login">https://portal.test/login</a>.\n'
                 b'    </body>\n</html>')}
    NEW = {"status": 401, "request_host": "portal.test", "t0": 0.0, "t1": 0.1, "headers": [
        ["content-type", "application/json"], ["cache-control", "no-cache, private"], ["content-length", "30"],
        ["vary", "access-control-request-method, access-control-request-headers"],
        ["access-control-allow-origin", "*"], ["x-request-id", "63d29cdc38da528dece527586b955320"],
        ["date", "Wed, 02 Dec 2026 01:55:33 GMT"]],
        "body": b'{"message":"Unauthenticated."}'}

    def matches(self, new, headers):
        acc = Accepted.load(os.path.join(PARITY_DIR, "accepted.json"))
        found = diff.compare(self.OLD, new)[0]
        return found, [acc.match(self.ROUTE, d, headers) for d in found]

    def test_the_measured_pair_is_fully_accepted_one_entry_per_difference(self):
        found, matched = self.matches(self.NEW, self.NO_ACCEPT_BAD_TOKEN)
        self.assertEqual([d["where"] for d in found], ["status", "header:content-type", "header:location", "body"])
        self.assertEqual(sorted(matched), [0, 1, 2, 3])

    def test_not_accepted_when_the_request_sends_accept_or_no_token(self):
        for headers in ({**self.NO_ACCEPT_BAD_TOKEN, "Accept": "application/json"}, {}):
            self.assertEqual(set(self.matches(self.NEW, headers)[1]), {None}, headers)

    def test_another_new_outcome_is_not_accepted(self):
        server_error = {**self.NEW, "status": 500, "body": b'{"message":"Server Error"}'}
        found, matched = self.matches(server_error, self.NO_ACCEPT_BAD_TOKEN)
        unmatched = [d["where"] for d, m in zip(found, matched) if m is None]
        self.assertEqual(unmatched, ["status", "body"])
        redirect_elsewhere = {**self.NEW, "headers": self.NEW["headers"] + [["location", "https://portal.test/elsewhere"]]}
        found, matched = self.matches(redirect_elsewhere, self.NO_ACCEPT_BAD_TOKEN)
        self.assertEqual([d["where"] for d, m in zip(found, matched) if m is None], ["header:location"])

    def test_another_old_body_is_not_accepted(self):
        acc = Accepted.load(os.path.join(PARITY_DIR, "accepted.json"))
        for body in (b"<html><body>Whoops, something went wrong</body></html>", b""):
            found = diff.compare({**self.OLD, "body": body}, self.NEW)[0]
            unmatched = [d["where"] for d in found if acc.match(self.ROUTE, d, self.NO_ACCEPT_BAD_TOKEN) is None]
            self.assertEqual(unmatched, ["body"], body)

    def test_every_entry_pins_both_sides(self):
        acc = Accepted.load(os.path.join(PARITY_DIR, "accepted.json"))
        for entry in acc.entries:
            if entry["route"] == self.ROUTE:
                self.assertIn("left", entry, entry["where"])
                self.assertIn("right", entry, entry["where"])

    def test_other_route_is_not_accepted(self):
        acc = Accepted.load(os.path.join(PARITY_DIR, "accepted.json"))
        status = diff.compare(self.OLD, self.NEW)[0][0]
        self.assertIsNone(acc.match("PATCH api/user", status, self.NO_ACCEPT_BAD_TOKEN))

if __name__ == "__main__":
    unittest.main()
