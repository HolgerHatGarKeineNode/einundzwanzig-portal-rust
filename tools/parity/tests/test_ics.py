"""Unit tests for the event-level ICS comparison (lib/ics.py) as the diff engine applies it."""

import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import diff, ics  # noqa: E402

TZ = ("BEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\nBEGIN:DAYLIGHT\r\nDTSTART:20260329T020000\r\nTZOFFSETFROM:+0100\r\n"
      "TZOFFSETTO:+0200\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nDTSTART:20261025T030000\r\nTZOFFSETFROM:+0200\r\n"
      "TZOFFSETTO:+0100\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n")
NOOP_TZ = ("BEGIN:VTIMEZONE\r\nTZID:UTC\r\nBEGIN:STANDARD\r\nDTSTART:{noop}\r\nTZOFFSETFROM:+0000\r\n"
           "TZOFFSETTO:+0000\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n")
EVENT = {
    "UID": "meetup-event-{n}@einundzwanzig.space",
    "DTSTAMP": "20261202T040536Z",
    "DTSTART;TZID=Europe/Berlin": "20270912T18{n:02d}00",
    "DTEND;TZID=Europe/Berlin": "20270912T21{n:02d}00",
    "SUMMARY": "Stammtisch {n}",
    "SEQUENCE": "17{n:02d}000000",
    "STATUS": "CONFIRMED",
    "LOCATION": "Café Central\\, Marktplatz 1",
    "URL": "https://example.org/e/{n}",
    "DESCRIPTION": "[Stammtisch] [Einsteiger]\\n\\nWillkommen",
    "IMAGE;VALUE=URI;FMTTYPE=image/png;DISPLAY=BADGE": "https://portal.test/img/{n}.png",
}


def event(n, **override):
    props = {k: v.format(n=n) for k, v in EVENT.items()}
    for key, value in override.items():
        name = key.replace("__", ";").replace("_", "-")
        props = {k: v for k, v in props.items() if k.split(";")[0] != name.split(";")[0]}
        if value is not None:
            props[name] = value
    return "BEGIN:VEVENT\r\n" + "".join(f"{k}:{v}\r\n" for k, v in props.items()) + "END:VEVENT\r\n"


def calendar(events, name="EINUNDZWANZIG Portal", prodid="spatie/icalendar-generator", noop="20260307T040536", tz=TZ):
    head = (f"BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:{prodid}\r\nNAME:{name}\r\nX-WR-CALNAME:{name}\r\n"
            + tz + NOOP_TZ.format(noop=noop))
    return head + "".join(events) + "END:VCALENDAR\r\n"


def cap(text, ctype="text/calendar; charset=utf-8"):
    return {"status": 200, "headers": [["Content-Type", ctype]], "body": text.encode(), "t0": 1.0, "t1": 1.1,
            "request_host": "portal.test"}


def found(left, right):
    return [(d["path"], d["detail"]) for d in diff.compare(cap(left), cap(right))[0]]


BASE = calendar([event(1), event(2), event(3)])


class EquivalentCalendars(unittest.TestCase):
    def test_identical_calendars_have_no_difference(self):
        self.assertEqual(found(BASE, BASE), [])

    def test_dtstamp_prodid_and_noop_transition_time_are_ignored(self):
        other = calendar([event(1, DTSTAMP="20990101T000000Z"), event(2), event(3)], prodid="einundzwanzig-portal-rust",
                         noop="20260307T235959")
        self.assertEqual(found(BASE, other), [])

    def test_event_order_property_order_and_parameter_order_are_ignored(self):
        reordered = calendar([event(3), event(1), event(2)]).replace(
            "IMAGE;VALUE=URI;FMTTYPE=image/png;DISPLAY=BADGE", 'IMAGE;DISPLAY=BADGE;FMTTYPE=image/png;VALUE="URI"')
        lines = BASE.split("\r\n")
        self.assertEqual(found(BASE, reordered), [])
        self.assertNotEqual(lines, reordered.split("\r\n"))

    def test_folding_and_text_escaping_are_compared_semantically(self):
        folded = BASE.replace("SUMMARY:Stammtisch 2\r\n", "SUMMARY:Stamm\r\n tisch 2\r\n")
        self.assertEqual(found(BASE, folded), [])
        self.assertEqual(ics.unescape_text("a\\, b\\; c\\\\ d\\nе"), "a, b; c\\ d\nе")
        upper_n = BASE.replace("[Einsteiger]\\n\\nWillkommen", "[Einsteiger]\\N\\NWillkommen")
        self.assertNotEqual(upper_n, BASE)
        self.assertEqual(found(BASE, upper_n), [])  # RFC 5545 3.3.11: \N and \n are the same newline


class EventDifferences(unittest.TestCase):
    UID = "meetup-event-2@einundzwanzig.space"

    def test_wrong_dtstart_is_one_difference_at_that_event(self):
        wrong = calendar([event(1), event(2, DTSTART__TZID="x"), event(3)]).replace(
            "DTSTART;TZID=x:x", "DTSTART;TZID=Europe/Berlin:20270912T190200")
        self.assertEqual(found(BASE, wrong), [(f"VEVENT[{self.UID}].DTSTART", "value")])

    def test_dtstart_in_another_timezone_parameter_is_a_difference(self):
        utc = BASE.replace("DTSTART;TZID=Europe/Berlin:20270912T180200", "DTSTART:20270912T160200Z")
        self.assertEqual(found(BASE, utc), [(f"VEVENT[{self.UID}].DTSTART", "value")])

    def test_missing_and_extra_events_are_one_difference_each(self):
        self.assertEqual(found(BASE, calendar([event(1), event(3)])), [(f"VEVENT[{self.UID}]", "missing on right")])
        self.assertEqual(found(BASE, calendar([event(1), event(2), event(3), event(4)])),
                         [("VEVENT[meetup-event-4@einundzwanzig.space]", "missing on left")])

    def test_every_contract_field_and_the_other_properties_are_compared(self):
        for field in ("SUMMARY", "DTEND", "LOCATION", "URL", "STATUS", "SEQUENCE", "DESCRIPTION", "IMAGE"):
            wrong = calendar([event(1), event(2, **{field: "parity-changed"}), event(3)])
            self.assertEqual(found(BASE, wrong), [(f"VEVENT[{self.UID}].{field}", "value")], field)
        self.assertEqual(set(ics.CONTRACT_EVENT_FIELDS),
                         {"UID", "SUMMARY", "DTSTART", "DTEND", "LOCATION", "URL", "STATUS", "SEQUENCE"})

    def test_property_missing_on_one_side_is_reported(self):
        no_url = calendar([event(1), event(2, URL=None), event(3)])
        self.assertEqual(found(BASE, no_url), [(f"VEVENT[{self.UID}].URL", "missing on right")])

    def test_status_cancelled_is_a_difference(self):
        cancelled = calendar([event(1), event(2, STATUS="CANCELLED"), event(3)])
        diffs = diff.compare(cap(BASE), cap(cancelled))[0]
        self.assertEqual([(d["path"], d["left"], d["right"]) for d in diffs],
                         [(f"VEVENT[{self.UID}].STATUS", json.dumps("CONFIRMED"), json.dumps("CANCELLED"))])

    def test_duplicate_uid_is_reported(self):
        self.assertEqual(found(BASE, calendar([event(1), event(2), event(2), event(3)])),
                         [(f"VEVENT[{self.UID}]", "duplicate UID")])


class CalendarDifferences(unittest.TestCase):
    def test_calendar_name_is_compared(self):
        self.assertEqual(found(BASE, calendar([event(1), event(2), event(3)], name="Twenty-one")),
                         [("VCALENDAR.NAME", "value"), ("VCALENDAR.X-WR-CALNAME", "value")])

    def test_missing_timezone_and_changed_transitions_are_reported(self):
        self.assertEqual(found(BASE, calendar([event(1), event(2), event(3)], tz="")),
                         [("VTIMEZONE[Europe/Berlin]", "missing on right")])
        shifted = calendar([event(1), event(2), event(3)], tz=TZ.replace("20261025T030000", "20261025T020000"))
        self.assertEqual(len(found(BASE, shifted)), 1)
        self.assertTrue(found(BASE, shifted)[0][1].startswith("transitions differ"))

    def test_no_calendar_on_one_side(self):
        self.assertEqual(found(BASE, ""), [("VCALENDAR", "calendar count 1 != 0")] +
                         [("VCALENDAR." + p, "missing on right") for p in ("NAME", "VERSION", "X-WR-CALNAME")] +
                         [("VTIMEZONE[Europe/Berlin]", "missing on right"), ("VTIMEZONE[UTC]", "missing on right")] +
                         [(f"VEVENT[meetup-event-{n}@einundzwanzig.space]", "missing on right") for n in (1, 2, 3)])

    def test_non_calendar_right_side_falls_back_to_a_text_difference(self):
        diffs = diff.compare(cap(BASE), cap("<html>404</html>", "text/html"))[0]
        self.assertEqual([d["where"] for d in diffs], ["header:content-type", "body"])


if __name__ == "__main__":
    unittest.main()
