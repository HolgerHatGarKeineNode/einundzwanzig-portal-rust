"""Unit tests for the parity diff engine and the mutation planter.

Run: python3 -m unittest discover -s tools/parity/tests
"""

import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import diff, ics  # noqa: E402
from lib.mutation_proxy import plant  # noqa: E402


def cap(body, status=200, headers=None, ctype="application/json", t0=1000.0, t1=1000.5, request_host="portal.test"):
    raw = body if isinstance(body, bytes) else json.dumps(body).encode()
    hdrs = [["Content-Type", ctype]] + [list(h) for h in (headers or [])]
    return {"status": status, "headers": hdrs, "body": raw, "t0": t0, "t1": t1, "request_host": request_host}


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
        self.assertEqual([(d["where"], d["path"], d["left"], d["right"]) for d in diffs(a, c)],
                         [("header:set-cookie", "max-age", ["XSRF-TOKEN=59999940"], ["XSRF-TOKEN=59999930"])])

    def test_cookie_form_and_lifetime_are_two_separate_differences(self):
        """Accepting the form (path "") must never accept another lifetime (path "max-age")."""
        old = cap({}, headers=[("Set-Cookie", "XSRF-TOKEN=a; expires=Thu, 26 Oct 2028 18:47:22 GMT; Max-Age=59999940; path=/; samesite=lax")])
        same_age = cap({}, headers=[("Set-Cookie", "XSRF-TOKEN=b; SameSite=Lax; Path=/; Max-Age=59999940")])
        short = cap({}, headers=[("Set-Cookie", "XSRF-TOKEN=b; SameSite=Lax; Path=/; Max-Age=7200")])
        self.assertEqual([d["path"] for d in diffs(old, same_age)], [""])
        self.assertEqual([d["path"] for d in diffs(old, short)], ["", "max-age"])
        no_age = cap({}, headers=[("Set-Cookie", "XSRF-TOKEN=b; SameSite=Lax; Path=/")])
        self.assertEqual([d["path"] for d in diffs(old, no_age)], ["", "max-age"])

    def test_rate_limit_remaining_only_in_throttle_scenario(self):
        a = cap({}, headers=[("X-RateLimit-Remaining", "59"), ("X-RateLimit-Limit", "60")])
        b = cap({}, headers=[("X-RateLimit-Remaining", "58"), ("X-RateLimit-Limit", "60")])
        self.assertEqual(diffs(a, b), [])
        self.assertEqual(len(diffs(a, b, "throttle")), 1)


class RequestId(unittest.TestCase):
    """X-Request-Id compares as <request-id> only when both sides sent one generated ID; every other header
    (Host, Vary included) is strict."""

    RID = ("X-Request-Id", "0123456789abcdef0123456789abcdef")
    RID2 = ("X-Request-Id", "fedcba9876543210fedcba9876543210")

    def wheres(self, left_headers, right_headers):
        return [d["where"] for d in diffs(cap({}, headers=left_headers), cap({}, headers=right_headers))]

    def test_two_generated_ids_compare_equal(self):
        self.assertEqual(self.wheres([self.RID], [self.RID2]), [])

    def test_one_sided_request_id_diffs(self):
        self.assertEqual(self.wheres([], [self.RID]), ["header:x-request-id"])
        self.assertEqual(self.wheres([self.RID], []), ["header:x-request-id"])

    def test_request_id_in_another_format_still_diffs(self):
        for value in ("0123456789ABCDEF0123456789ABCDEF", "0123456789abcdef0123456789abcde",
                      "0123456789abcdef0123456789abcdef0", "countries#base", ""):
            self.assertEqual(self.wheres([self.RID], [("X-Request-Id", value)]), ["header:x-request-id"], value)

    def test_request_id_twice_still_diffs(self):
        self.assertEqual(self.wheres([self.RID], [self.RID2, self.RID2]), ["header:x-request-id"])

    def test_host_and_vary_are_strict(self):
        self.assertEqual(self.wheres([("Host", "portal.test")], []), ["header:host"])
        cors = ("Vary", "access-control-request-method, access-control-request-headers")
        self.assertEqual(self.wheres([], [cors]), ["header:vary"])
        self.assertEqual(self.wheres([cors], [cors]), [])

    def test_the_normalizer_carries_a_reason(self):
        self.assertGreater(len(diff.NORMALIZATIONS["request-id"]), 40)


class ServeDirMtime(unittest.TestCase):
    """A public/ file's ETag and Last-Modified carry the checkout's mtime; only that part is dropped."""

    REF = [("ETag", '"6b1430f8.06e6613e-22"'), ("Last-Modified", "Sat, 05 Dec 2026 15:42:48 GMT")]
    TOUCHED = [("ETag", '"6b158203.11798a70-22"'), ("Last-Modified", "Sun, 06 Dec 2026 15:40:51 GMT")]

    def wheres(self, left_headers, right_headers, left_body=b"x", right_body=b"x"):
        return [d["where"] for d in diffs(cap(left_body, headers=left_headers, ctype="text/plain"),
                                          cap(right_body, headers=right_headers, ctype="text/plain"))]

    def test_another_mtime_compares_equal(self):
        self.assertEqual(self.wheres(self.REF, self.TOUCHED), [])

    def test_another_size_still_diffs(self):
        grown = [("ETag", '"6b158203.11798a70-44"'), self.TOUCHED[1]]
        self.assertEqual(self.wheres(self.REF, grown, right_body=b"xy"), ["header:etag", "body"])

    def test_a_missing_last_modified_still_diffs(self):
        self.assertEqual(self.wheres(self.REF, self.TOUCHED[:1]), ["header:last-modified"])

    def test_without_two_serve_dir_etags_both_headers_are_strict(self):
        content_hash = [("ETag", '"BO_YYuMj"'), self.TOUCHED[1]]
        self.assertEqual(self.wheres(self.REF, content_hash), ["header:etag", "header:last-modified"])
        self.assertEqual(self.wheres(self.REF[1:], self.TOUCHED[1:]), ["header:last-modified"])

    def test_the_normalizer_carries_a_reason(self):
        self.assertGreater(len(diff.NORMALIZATIONS["serve-dir-mtime"]), 40)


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


class IcsNowCrossing(unittest.TestCase):
    """OLD's feed drops an event once `start >= now()` fails; a request pair that straddles that instant sees it
    on the earlier side only (measured 2026-12-02: meetup-event-4138, 18:00 Europe/Berlin)."""

    EVENT = "BEGIN:VEVENT\r\nUID:e1\r\nSUMMARY:Gummersbach\r\nDTSTART:{start}\r\n{extra}END:VEVENT\r\n"

    def ics(self, with_event, start="19700101T001641Z", extra="", t0=1000.0, t1=1000.5):
        event = self.EVENT.format(start=start, extra=extra) if with_event else ""
        body = f"BEGIN:VCALENDAR\r\nPRODID:x\r\n{event}END:VCALENDAR\r\n".encode()
        return cap(body, ctype="text/calendar", t0=t0, t1=t1)

    def run_pair(self, left_has, right_has, **kw):
        left = self.ics(left_has, **kw)
        right = self.ics(right_has, **{**kw, "t0": 1002.0, "t1": 1002.5})
        return diff.compare(left, right)

    def test_event_gone_on_the_later_side_after_its_start_is_info(self):  # boundary 1001 in [1000, 1002.5)
        found, infos = self.run_pair(True, False)
        self.assertEqual(found, [])
        self.assertEqual([i["path"] for i in infos], ["VEVENT[e1]"])

    def test_event_appearing_on_the_later_side_still_diffs(self):
        found, _infos = self.run_pair(False, True)
        self.assertEqual([(d["path"], d["detail"]) for d in found], [("VEVENT[e1]", "missing on left")])

    def test_boundary_outside_the_two_requests_still_diffs(self):
        for start in ("19700101T001630Z", "19700101T001700Z"):  # 990 before, 1020 after the span
            found, _ = self.run_pair(True, False, start=start)
            self.assertEqual(len(found), 1, start)

    def test_floating_time_has_no_instant_and_still_diffs(self):
        self.assertEqual(len(self.run_pair(True, False, start="19700101T001641")[0]), 1)

    def test_cancelled_event_boundary_is_thirty_days_after_start(self):
        start = "19691202T001641Z"  # 1001 - 30 days
        self.assertEqual(self.run_pair(True, False, start=start, extra="STATUS:CANCELLED\r\n")[0], [])
        self.assertEqual(len(self.run_pair(True, False, start=start)[0]), 1)

    def test_measured_case_berlin_wall_time(self):
        props = {"DTSTART": ["TZID=Europe/Berlin:20261202T180000"]}
        self.assertEqual(ics.feed_boundary(props), 1796230800.0)  # 2026-12-02T17:00:00Z


class RandomByDesign(unittest.TestCase):
    def page(self, n):
        return cap(f'<img src="https://portal.test/img/vin_diesel/vin_diesel{n}.webp">'.encode(), 404, ctype="text/html")

    def test_documented_random_image_is_normalized(self):
        self.assertEqual(diffs(self.page(2), self.page(8)), [])

    def test_value_outside_the_documented_range_stays_a_difference(self):
        self.assertEqual(len(diffs(self.page(2), self.page(10))), 1)

    def test_other_text_differences_stay(self):
        self.assertEqual(len(diffs(cap(b"<p>a</p>", ctype="text/html"), cap(b"<p>b</p>", ctype="text/html"))), 1)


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
        self.assertIsNone(plant("ics-drop", 200, [("Content-Type", "application/json")], self.CAL))
        self.assertIsNone(plant("ics-dtstart", 200, [("Content-Type", "text/calendar")], b"BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n"))
        self.assertIsNone(plant("image-size", 200, [("Content-Type", "image/svg+xml")], b"<svg/>"))
        self.assertIsNone(plant("image-size", 404, [("Content-Type", "image/webp")], self.webp()))
        self.assertIsNone(plant("image-size", 200, [("Content-Type", "image/webp")], b"broken"))

    CAL = ("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:meetup-event-7@x\r\nDTSTART;TZID=Europe/Berlin:"
           "20270912T230000\r\nSUMMARY:A long summary that the generator folds at seventy-five octets so the\r\n "
           "planter must unfold first\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:meetup-event-8@x\r\nDTSTART:20270913\r\n"
           "SUMMARY:B\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").encode()

    @staticmethod
    def webp(size=(64, 48)):
        import io
        from PIL import Image
        out = io.BytesIO()
        Image.new("RGB", size, (200, 100, 0)).save(out, "WEBP")
        return out.getvalue()

    def test_ics_and_image_mutations_are_reported_exactly_once_at_their_path(self):
        cal = [("Content-Type", "text/calendar; charset=utf-8")]
        for kind, expected in (("ics-dtstart", "VEVENT[meetup-event-7@x].DTSTART"), ("ics-drop", "VEVENT[meetup-event-7@x]")):
            _, body, where, path = plant(kind, 200, cal, self.CAL)
            self.assertEqual(path, expected)
            found = diffs(cap(self.CAL, ctype=cal[0][1]), cap(body, ctype=cal[0][1]))
            self.assertEqual([(d["where"], d["path"]) for d in found], [(where, path)], kind)
        _, body, _, _ = plant("ics-dtstart", 200, cal, self.CAL)
        self.assertIn(b"DTSTART;TZID=Europe/Berlin:20270912T000000", body)  # 23h + 1 wraps, TZID kept
        img = [("Content-Type", "image/webp")]
        _, body, where, path = plant("image-size", 200, img, self.webp())
        found = diffs(cap(self.webp(), ctype="image/webp"), cap(body, ctype="image/webp"))
        self.assertEqual([(d["where"], d["path"], d["left"], d["right"]) for d in found],
                         [(where, path, json.dumps("64x48"), json.dumps("32x24"))])


if __name__ == "__main__":
    unittest.main()
