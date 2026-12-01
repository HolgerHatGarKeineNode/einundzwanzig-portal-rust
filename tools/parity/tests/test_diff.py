"""Unit tests for the parity diff engine and the mutation planter.

Run: cd tools/parity && python3 -m unittest discover -s tests
"""

import json
import unittest

from lib import diff
from lib.mutation_proxy import plant


def cap(body, status=200, headers=None, ctype="application/json", t0=1000.0, t1=1000.5):
    raw = body if isinstance(body, bytes) else json.dumps(body).encode()
    hdrs = [["Content-Type", ctype]] + [list(h) for h in (headers or [])]
    return {"status": status, "headers": hdrs, "body": raw, "t0": t0, "t1": t1}


def diffs(left, right, scenario="read"):
    return diff.compare(left, right, scenario)[0]


class StrictJson(unittest.TestCase):
    def test_identical_bodies_have_no_difference(self):
        self.assertEqual(diffs(cap({"a": [1, "x"]}), cap({"a": [1, "x"]})), [])

    def test_key_order_is_ignored(self):
        self.assertEqual(diffs(cap(b'{"a":1,"b":2}'), cap(b'{"b":2,"a":1}')), [])

    def test_numeric_string_is_not_a_number(self):
        found = diffs(cap({"lat": "12.5"}), cap({"lat": 12.5}))
        self.assertEqual([(d["path"], d["detail"]) for d in found], [("$.lat", "type string != float")])

    def test_int_is_not_float_and_bool_is_not_int(self):
        self.assertEqual(len(diffs(cap(b"[1]"), cap(b"[1.0]"))), 1)
        self.assertEqual(len(diffs(cap(b"[true]"), cap(b"[1]"))), 1)

    def test_empty_array_is_not_empty_object(self):
        self.assertEqual(diffs(cap(b"[]"), cap(b"{}"))[0]["detail"], "type array != object")

    def test_array_order_is_strict(self):
        self.assertEqual(len(diffs(cap([1, 2]), cap([2, 1]))), 2)

    def test_dropped_item_is_one_difference_at_the_array(self):
        found = diffs(cap({"xs": [1, 2, 3, 4]}), cap({"xs": [2, 3, 4]}))
        self.assertEqual(len(found), 1)
        self.assertEqual(found[0]["path"], "$.xs")
        self.assertIn("first divergence at index 0", found[0]["detail"])

    def test_escaping_only_difference_is_info_not_difference(self):
        d, infos = diff.compare(cap(b'{"u":"a\\/b"}'), cap(b'{"u":"a/b"}'))
        self.assertEqual(d, [])
        self.assertEqual(len(infos), 1)


class Headers(unittest.TestCase):
    def test_transport_noise_is_dropped(self):
        left = cap({}, headers=[("Date", "Mon"), ("Server", "a"), ("Content-Length", "2")])
        right = cap({}, headers=[("Date", "Tue"), ("Server", "b"), ("Content-Length", "9")])
        self.assertEqual(diffs(left, right), [])

    def test_unknown_headers_are_strict(self):
        found = diffs(cap({}, headers=[("Cache-Control", "no-cache")]), cap({}, headers=[("Cache-Control", "private")]))
        self.assertEqual(found[0]["where"], "header:cache-control")

    def test_location_and_status_are_strict(self):
        found = diffs(cap(b"", 301, [("Location", "http://portal.test/a")], "text/html"),
                      cap(b"", 302, [("Location", "http://portal.test/b")], "text/html"))
        self.assertEqual({d["where"] for d in found}, {"status", "header:location"})

    def test_cookie_value_and_expiry_normalized_but_name_and_attributes_strict(self):
        a = cap({}, headers=[("Set-Cookie", "XSRF-TOKEN=abc; expires=Mon, 01 Dec 2026 10:00:00 GMT; path=/; samesite=lax")])
        b = cap({}, headers=[("Set-Cookie", "XSRF-TOKEN=xyz; expires=Mon, 01 Dec 2026 10:00:01 GMT; path=/; samesite=lax")])
        self.assertEqual(diffs(a, b), [])
        c = cap({}, headers=[("Set-Cookie", "XSRF-TOKEN=xyz; expires=Mon, 01 Dec 2026 10:00:01 GMT; path=/; samesite=strict")])
        self.assertEqual(len(diffs(a, c)), 1)

    def test_cookie_max_age_tolerates_two_seconds_not_more(self):
        a = cap({}, headers=[("Set-Cookie", "XSRF-TOKEN=a; max-age=59999940; path=/")])
        b = cap({}, headers=[("Set-Cookie", "XSRF-TOKEN=b; max-age=59999939; path=/")])
        c = cap({}, headers=[("Set-Cookie", "XSRF-TOKEN=c; max-age=59999930; path=/")])
        self.assertEqual(diffs(a, b), [])
        self.assertEqual(len(diffs(a, c)), 1)

    def test_rate_limit_remaining_only_in_throttle_scenario(self):
        a = cap({}, headers=[("X-RateLimit-Remaining", "59"), ("X-RateLimit-Limit", "60")])
        b = cap({}, headers=[("X-RateLimit-Remaining", "58"), ("X-RateLimit-Limit", "60")])
        self.assertEqual(diffs(a, b), [])
        self.assertEqual(len(diffs(a, b, "throttle")), 1)


class NowWindow(unittest.TestCase):
    def test_write_timestamp_inside_window_is_normalized(self):
        a = cap({"created_at": "1970-01-01T00:16:40+00:00"}, t0=1000.0, t1=1000.2)
        b = cap({"created_at": "1970-01-01T00:16:41+00:00"}, t0=1001.0, t1=1001.2)
        self.assertEqual(diffs(a, b, "write"), [])

    def test_write_timestamp_outside_window_stays_a_difference(self):
        a = cap({"created_at": "1970-01-01T00:16:40+00:00"}, t0=1000.0, t1=1000.2)
        b = cap({"created_at": "1970-01-01T00:00:00+00:00"}, t0=1000.0, t1=1000.2)
        self.assertEqual(len(diffs(a, b, "write")), 1)

    def test_reads_never_normalize_timestamps(self):
        a = cap({"created_at": "1970-01-01T00:16:40+00:00"}, t0=1000.0, t1=1000.2)
        b = cap({"created_at": "1970-01-01T00:16:41+00:00"}, t0=1000.0, t1=1000.2)
        self.assertEqual(len(diffs(a, b, "read")), 1)


class Ics(unittest.TestCase):
    ICS = ("BEGIN:VCALENDAR\r\nPRODID:x\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTAMP:{stamp}\r\nSUMMARY:{summary}\r\n"
           " continued\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")

    def ics(self, stamp="20261201T000000Z", summary="Meetup"):
        return cap(self.ICS.format(stamp=stamp, summary=summary).encode(), ctype="text/calendar; charset=utf-8")

    def test_dtstamp_is_ignored(self):
        self.assertEqual(diffs(self.ics(), self.ics(stamp="20261201T000001Z")), [])

    def test_event_fields_are_strict_and_unfolded(self):
        found = diffs(self.ics(), self.ics(summary="Other"))
        self.assertEqual(len(found), 1)
        self.assertIn("Meetupcontinued", found[0]["left"])


    TZ = ("BEGIN:VCALENDAR\r\nBEGIN:VTIMEZONE\r\nTZID:X\r\nBEGIN:STANDARD\r\nDTSTART:{start}\r\n"
          "TZOFFSETFROM:{frm}\r\nTZOFFSETTO:+0000\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\nEND:VCALENDAR\r\n")

    def tz(self, start, frm="+0000"):
        return cap(self.TZ.format(start=start, frm=frm).encode(), ctype="text/calendar")

    def test_noop_transition_start_is_ignored(self):
        self.assertEqual(diffs(self.tz("20260306T222437"), self.tz("20260306T222447")), [])

    def test_real_transition_start_is_strict(self):
        self.assertEqual(len(diffs(self.tz("20260306T222437", "+0100"), self.tz("20260306T222447", "+0100"))), 1)


class RandomByDesign(unittest.TestCase):
    def page(self, n):
        return cap(f'<img src="https://portal.test/img/vin_diesel/vin_diesel{n}.webp">'.encode(), 404, ctype="text/html")

    def test_documented_random_image_is_normalized(self):
        self.assertEqual(diffs(self.page(2), self.page(8)), [])

    def test_value_outside_the_documented_range_stays_a_difference(self):
        self.assertEqual(len(diffs(self.page(2), self.page(10))), 1)

    def test_other_text_differences_stay(self):
        self.assertEqual(len(diffs(cap(b"<p>a</p>", ctype="text/html"), cap(b"<p>b</p>", ctype="text/html"))), 1)


class AcceptedList(unittest.TestCase):
    def test_matching_entry_counts_hits_and_unmatched_is_stale(self):
        acc = diff.Accepted([
            {"route": "GET|HEAD api/cities", "where": "body", "path": "$[*].flag", "reason": "r", "approved": "2026-12-01"},
            {"route": "GET|HEAD api/never", "where": "body", "path": "$", "reason": "r", "approved": "2026-12-01"},
        ])
        self.assertEqual(acc.match("GET|HEAD api/cities", {"where": "body", "path": "$[3].flag"}), 0)
        self.assertIsNone(acc.match("GET|HEAD api/cities", {"where": "body", "path": "$[3].name"}))
        self.assertEqual([e["route"] for e in acc.stale()], ["GET|HEAD api/never"])

    def test_entry_without_reason_or_approval_is_rejected(self):
        with self.assertRaises(ValueError):
            diff.Accepted([{"route": "x", "where": "body", "path": "$"}])


class Planter(unittest.TestCase):
    def test_each_planted_mutation_is_reported_exactly_once_at_its_path(self):
        body = json.dumps({"items": [{"name": "a", "lat": "12.5"}, {"name": "b", "lat": "1.0"}]}).encode()
        headers = [("Content-Type", "application/json")]
        for kind in ("decimal", "drop", "field"):
            new_headers, new_body, where, path = plant(kind, 200, headers, body)
            found = diffs(cap(body), cap(new_body))
            self.assertEqual([(d["where"], d["path"]) for d in found], [(where, path)], kind)
        loc = [("Location", "http://portal.test/x")]
        new_headers, _, where, _ = plant("location", 302, loc, b"")
        self.assertEqual([d["where"] for d in diffs(cap(b"", 302, loc, "text/html"), cap(b"", 302, new_headers, "text/html"))],
                         [where])

    def test_ineligible_response_is_left_alone(self):
        self.assertIsNone(plant("decimal", 200, [("Content-Type", "application/json")], b'{"a":"x"}'))
        self.assertIsNone(plant("location", 200, [("Content-Type", "application/json")], b"{}"))


if __name__ == "__main__":
    unittest.main()
