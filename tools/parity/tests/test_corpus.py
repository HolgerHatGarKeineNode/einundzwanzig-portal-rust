"""Unit tests for the P4 part of the request corpus (lib/corpus.py): coverage and parameter choice."""

import datetime as dt
import os
import sys
import unittest
from urllib.parse import parse_qsl, urlsplit

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import corpus, images  # noqa: E402

TODAY = dt.date(2026, 12, 2)
EXTRAS = {"gate_token": "parity-gate-test", "image_fixtures": [f"parity-fixtures-x/{n}" for n in images.FIXTURE_NAMES],
          "flag_files": {"country-de.svg", "country-at.svg"}}


def fake_sql(query):
    if "from media" in query:
        return [("11", "logo one.png")]
    if "code from countries" in query:
        return [("de",), ("at",), ("xk",)]
    return [("5",), ("6",)]


def build(extras=EXTRAS):
    return corpus.build(fake_sql, TODAY, extras)


P4_ROUTES = [
    "GET|HEAD api/countries", "GET|HEAD api/lecturers", "GET|HEAD api/lecturers/{lecturer}", "GET|HEAD api/courses",
    "GET|HEAD api/courses/{course}", "GET|HEAD api/nostrplebs", "GET|HEAD api/mobile/meetups",
    "GET|HEAD api/meetup-leaders", "GET|HEAD api/meetup-events", "GET|HEAD api/meetup-events/{date}",
    "GET|HEAD api/btc-map-communities", "GET|HEAD api/changes", "GET|HEAD api/meetup/ical",
    "GET|HEAD api/verein/gated-meetups", "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS|QUERY /",
    "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS|QUERY {country:code}/venues",
    "GET|HEAD {country:code}/meetup/overview", "GET|HEAD {country:code}/meetup/world",
    "GET|HEAD {country:code}/meetup/meetup-events", "GET|HEAD dashboard", "GET|HEAD error/{code}",
    "GET|HEAD vendor/blade-flags/{flag}", "GET|HEAD img/{path}", "GET|HEAD img-public/{path}",
    "GET|HEAD stream-calendar", "GET|HEAD {country:code}/meetup/stream-calendar",
]


class Coverage(unittest.TestCase):
    def test_every_p4_route_has_a_request(self):
        routes = {r["route"] for r in build()}
        self.assertEqual([k for k in P4_ROUTES if k not in routes], [])

    def test_ids_unique_and_body_modes_known(self):
        reqs = build()
        self.assertEqual(len({r["id"] for r in reqs}), len(reqs))
        self.assertEqual({r["body"] for r in reqs}, {"compare", "html-redesign"})

    def test_no_request_can_answer_429(self):
        self.assertFalse([r["id"] for r in build() if "429" in r["target"]])


class Parameters(unittest.TestCase):
    def queries(self, route):
        return [dict(parse_qsl(urlsplit(r["target"]).query, keep_blank_values=True)) | {"#": r["target"]}
                for r in build() if r["route"] == route]

    def test_ics_covers_every_query_parameter_old_reads(self):
        keys = set().union(*[q.keys() for q in self.queries("GET|HEAD stream-calendar")])
        self.assertTrue({"meetup", "my[]", "country", "language", "timezone"} <= keys, keys)
        self.assertTrue(all(r["body"] == "html-redesign" for r in build() if "stream-calendar" in r["route"]))

    def test_images_use_old_glide_parameters_in_order_and_every_fixture(self):
        reqs = [r for r in build() if r["route"] == "GET|HEAD img/{path}"]
        self.assertTrue(all(urlsplit(r["target"]).query == "w=900&h=900&fit=crop&fm=webp" for r in reqs))
        paths = {urlsplit(r["target"]).path for r in reqs}
        self.assertTrue({f"/img/parity-fixtures-x/{n}" for n in images.FIXTURE_NAMES} <= paths)
        self.assertIn("/img/public/11/logo%20one.png", paths)
        self.assertIn("/img/img/einundzwanzig.png", paths)
        self.assertTrue(any("/../" in p for p in paths))

    def test_verein_gate_with_without_and_wrong_token(self):
        reqs = [r for r in build() if r["route"] == "GET|HEAD api/verein/gated-meetups"]
        auth = [r["headers"].get("Authorization") for r in reqs]
        self.assertIn(None, auth)
        self.assertIn("Bearer parity-gate-test", auth)
        self.assertIn("Bearer parity-wrong-token", auth)
        self.assertTrue({"1", "true", "0", "false"} <= {dict(parse_qsl(urlsplit(r["target"]).query)).get("leaders_only")
                                                        for r in reqs})
        without = [r for r in build({**EXTRAS, "gate_token": None}) if r["route"] == "GET|HEAD api/verein/gated-meetups"]
        self.assertFalse([r for r in without if "parity-gate-test" in str(r["headers"])])

    def test_meetup_event_dates_cover_valid_end_of_month_and_unparseable(self):
        dates = {r["target"].rsplit("/", 1)[1] for r in build() if r["route"] == "GET|HEAD api/meetup-events/{date}"}
        self.assertIn("not-a-date", dates)
        self.assertIn("2027-02-30", dates)
        self.assertIn("2028-02-29", dates)
        self.assertTrue(any(d.endswith(("-31", "-30", "-28")) for d in dates), dates)

    def test_changes_cursor_variants(self):
        targets = [r["target"] for r in build() if r["route"] == "GET|HEAD api/changes"]
        self.assertIn("/api/changes", targets)
        joined = " ".join(targets)
        for needle in ("since=", "resource=", "limit=", "2000-01-01"):
            self.assertIn(needle, joined)

    def test_flags_sample_present_absent_and_wrong_case(self):
        names = {r["target"].rsplit("/", 1)[1] for r in build() if r["route"] == "GET|HEAD vendor/blade-flags/{flag}"}
        self.assertEqual(names, {"country-de.svg", "country-at.svg", "country-xk.svg", "country-DE.svg"})

    def test_country_segments_case_variants_and_the_unbound_404s(self):
        self.assertEqual(corpus._country_segments("de"),
                         [("first", "de"), ("upper", "DE"), ("unknown", "zz"), ("language-code", "en")])
        self.assertEqual(corpus._country_segments(None), [("unknown", "zz"), ("language-code", "en")])

    def test_the_unbound_country_404s_are_web_error_pages(self):
        bodies = {r["id"]: r.get("body", "compare") for r in build() if r["id"].startswith("redirect:{country}/")}
        self.assertEqual(bodies["redirect:{country}/venues=unknown"], "html-redesign")
        self.assertEqual(bodies["redirect:{country}/meetup/world=language-code"], "html-redesign")
        # The settings redirect binds no country and still redirects; a known country still redirects.
        self.assertEqual(bodies["redirect:{country}/settings=unknown"], "compare")
        self.assertTrue(all(body == "compare" for rid, body in bodies.items() if rid.endswith(("=first", "=upper"))))

    def test_meetup_event_filters_valid_invalid_and_the_month_path(self):
        answers = {"limit 2": [(7,), (9,)]}
        ones = {"min(start)": "2024-01-05", "date_trunc": "2025-03-01", "lower(k.code)": "de",
                "select meetup_id from": 9, "YYYY-MM-01": "2025-02-01"}
        b = corpus.Builder()
        corpus._meetup_event_filters(b, lambda q: next((v for k, v in answers.items() if k in q), []),
                                     lambda q: next((v for k, v in ones.items() if k in q), None), TODAY)
        params = {r["id"]: dict(parse_qsl(urlsplit(r["target"]).query, keep_blank_values=True)) for r in b.requests}
        self.assertEqual(params["meetup-events?meetup_id=csv-padded"], {"meetup_id": " 7, ,9 "})
        self.assertEqual(params["meetup-events?country=upper"], {"country": "DE"})
        self.assertEqual(params["meetup-events?from=week-ago"], {"from": "2026-11-25"})
        self.assertEqual(params["meetup-events?links"], {"meetup_id": "9", "from": "2024-01-05"})
        self.assertEqual(params["meetup-events?limit#no-accept"], {"limit": "1"})
        months = {r["id"]: urlsplit(r["target"]).path for r in b.requests if r["id"].startswith("meetup-events/")}
        self.assertEqual(months["meetup-events/{date}?links"], "/api/meetup-events/2025-02-01")
        self.assertEqual(months["meetup-events/{date}?upcoming=1"], "/api/meetup-events/2025-03-01")
        empty = corpus.Builder()
        corpus._meetup_event_filters(empty, lambda q: [], lambda q: None, TODAY)
        self.assertEqual(empty.requests, [])


if __name__ == "__main__":
    unittest.main()
