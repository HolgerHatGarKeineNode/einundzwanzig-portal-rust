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


class WebStackHeaderDecision(unittest.TestCase):
    """Owner decision 2026-12-02 (accepted.json): framework web-stack headers on every web response, the flag
    files' validators and /up's Cache-Control. Built from the shapes measured in run 20261202T080659Z-read; each
    accepted header with a changed value (or present on OLD) must stay an unaccepted difference."""

    WEB_ROUTES = ["GET|HEAD stream-calendar", "GET|HEAD {country:code}/meetup/stream-calendar", "GET|HEAD img/{path}",
                  "GET|HEAD img-public/{path}", "GET|HEAD error/{code}", "GET|HEAD {fallbackPlaceholder}",
                  "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS /", "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS {country:code}/venues",
                  "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS {country:code}/settings", "GET|HEAD {country:code}/meetup/overview",
                  "GET|HEAD {country:code}/meetup/world", "GET|HEAD {country:code}/meetup/meetup-events",
                  "GET|HEAD dashboard", "GET|HEAD vendor/blade-flags/{flag}"]
    OLD_COOKIES = [("Set-Cookie", "XSRF-TOKEN=o1; expires=Thu, 26 Oct 2028 18:47:22 GMT; Max-Age=59999940; path=/; samesite=lax"),
                   ("Set-Cookie", "einundzwanzig_app_session=o2; expires=Thu, 26 Oct 2028 18:47:22 GMT; Max-Age=59999940; "
                                  "path=/; httponly; samesite=lax")]
    NEW_COOKIES = [("set-cookie", "XSRF-TOKEN=n1; SameSite=Lax; Path=/; Max-Age=59999940"),
                   ("set-cookie", "einundzwanzig_app_session=n2; HttpOnly; SameSite=Lax; Path=/; Max-Age=59999940")]
    NEW_WEB = [("vary", "X-Inertia"), ("x-frame-options", "SAMEORIGIN"), ("x-content-type-options", "nosniff")]

    @classmethod
    def setUpClass(cls):
        cls.shipped = Accepted.load(os.path.join(PARITY_DIR, "accepted.json")).entries

    def capture(self, headers, status=404, ctype="text/html; charset=utf-8"):
        return {"status": status, "headers": [["Content-Type", ctype], ["Cache-Control", "no-cache, private"]]
                + [list(h) for h in headers], "body": b"<html></html>", "t0": 1.0, "t1": 1.1, "request_host": "portal.test"}

    def unaccepted(self, route, left_headers, right_headers, **kw):
        acc = Accepted([dict(e) for e in self.shipped])
        acc.note_request(route, {})
        found = diff.compare(self.capture(left_headers, **kw), self.capture(right_headers, **kw))[0]
        return [(d["where"], d["path"]) for d in found if acc.match(route, d, {}) is None]

    def new_web(self, **change):
        headers = [(n, change.get(n.replace("-", "_"), v)) for n, v in self.NEW_WEB]
        return [h for h in headers if h[1] is not None] + list(change.get("cookies", self.NEW_COOKIES))

    def test_measured_shape_is_fully_accepted_on_every_web_route(self):
        for route in self.WEB_ROUTES:
            self.assertEqual(self.unaccepted(route, self.OLD_COOKIES, self.new_web()), [], route)

    def test_same_headers_on_an_api_route_are_not_accepted(self):
        self.assertEqual(len(self.unaccepted("GET|HEAD api/meetups", self.OLD_COOKIES, self.new_web())), 4)

    def test_changed_security_and_vary_values_are_not_accepted(self):
        route = "GET|HEAD error/{code}"
        for header, value in (("x_frame_options", "DENY"), ("x_content_type_options", "nosniff, nosniff"),
                              ("vary", "X-Inertia, Accept-Encoding")):
            self.assertEqual(self.unaccepted(route, self.OLD_COOKIES, self.new_web(**{header: value})),
                             [("header:" + header.replace("_", "-"), "")], header)

    def test_header_on_old_too_is_not_accepted(self):
        old = self.OLD_COOKIES + [("X-Frame-Options", "DENY")]
        self.assertEqual(self.unaccepted("GET|HEAD error/{code}", old, self.new_web()), [("header:x-frame-options", "")])

    def test_changed_cookie_form_or_lifetime_is_not_accepted(self):
        route = "GET|HEAD stream-calendar"
        no_httponly = [self.NEW_COOKIES[0], ("set-cookie", "einundzwanzig_app_session=n2; SameSite=Lax; Path=/; Max-Age=59999940")]
        strict = [(n, v.replace("SameSite=Lax", "SameSite=Strict")) for n, v in self.NEW_COOKIES]
        renamed = [self.NEW_COOKIES[0], ("set-cookie", "laravel_session=n2; HttpOnly; SameSite=Lax; Path=/; Max-Age=59999940")]
        for name, cookies in (("no-httponly", no_httponly), ("samesite-strict", strict), ("renamed", renamed)):
            self.assertEqual(self.unaccepted(route, self.OLD_COOKIES, self.new_web(cookies=cookies)),
                             [("header:set-cookie", "")], name)
        short = [(n, v.replace("59999940", "7200")) for n, v in self.NEW_COOKIES]
        self.assertEqual(self.unaccepted(route, self.OLD_COOKIES, self.new_web(cookies=short)), [("header:set-cookie", "max-age")])

    def test_flag_validators_are_accepted_only_when_old_has_none(self):
        route, svg = "GET|HEAD vendor/blade-flags/{flag}", {"status": 200, "ctype": "image/svg+xml"}
        new = [("accept-ranges", "bytes"), ("last-modified", "Wed, 02 Dec 2026 06:37:17 GMT"), ("etag", '"6b0fbc9d.27942938-10f"')]
        self.assertEqual(self.unaccepted(route, [], new, **svg), [])
        self.assertEqual(self.unaccepted(route, [], [("accept-ranges", "none")] + new[1:], **svg), [("header:accept-ranges", "")])
        self.assertEqual(self.unaccepted(route, [("ETag", '"x"')], new, **svg), [("header:etag", "")])
        self.assertEqual(len(self.unaccepted("GET|HEAD img/{path}", [], new, **svg)), 3)

    def test_up_cache_control_accepted_only_as_measured(self):
        def cap(cc, side):
            c = self.capture([], status=200)
            c["headers"] = [h for h in c["headers"] if h[0] != "Cache-Control"] + ([["Cache-Control", cc]] if cc else [])
            return c
        acc = Accepted([dict(e) for e in self.shipped])
        acc.note_request("GET|HEAD up", {})
        for new_cc, accepted in ((None, True), ("no-store", False)):
            found = diff.compare(cap("no-cache, private", "l"), cap(new_cc, "r"))[0]
            self.assertEqual([acc.match("GET|HEAD up", d, {}) is not None for d in found], [accepted], new_cc)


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
