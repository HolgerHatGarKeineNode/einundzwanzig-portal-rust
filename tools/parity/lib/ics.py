"""Event-level iCalendar comparison (P4 contract: inventory 2e, plan DoD "ICS").

Both bodies are parsed (RFC 5545 line unfolding, BEGIN/END nesting) and compared
as sets, never as bytes or as ordered lists:

- calendar level: every VCALENDAR property except PRODID (NAME, X-WR-CALNAME,
  VERSION, X-WR-TIMEZONE, ...), and the timezones: the set of VTIMEZONE TZIDs,
  plus each shared TZID's transitions (kind, DTSTART, TZOFFSETFROM, TZOFFSETTO);
- event level: the VEVENTs keyed by UID. An event only on one side is ONE
  difference ("missing on right" / "missing on left"); for an event on both sides
  every property except DTSTAMP is compared. The contract minimum
  (CONTRACT_EVENT_FIELDS) is a subset of that: DESCRIPTION, IMAGE and any other
  property OLD emits are compared too, because a subscriber's client shows them.

Values are compared semantically: parameter names upper-cased and sorted,
parameter quotes dropped, TEXT values unescaped (RFC 5545 3.3.11). A property that
occurs several times is compared as a sorted list.

Paths: VCALENDAR.<PROP>, VTIMEZONE[<tzid>], VEVENT[<uid>], VEVENT[<uid>].<PROP>.
"""

from __future__ import annotations

import datetime as dt
import re
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError

CONTRACT_EVENT_FIELDS = ("UID", "SUMMARY", "DTSTART", "DTEND", "LOCATION", "URL", "STATUS", "SEQUENCE")
DROPPED_CALENDAR_PROPS = {"PRODID"}
DROPPED_EVENT_PROPS = {"DTSTAMP"}
# OLD MeetupEvent::scopeVisibleInCalendarFeed: `->where('start', '>=', now())`, and for a cancelled event
# `->where('start', '>=', now()->subDays(self::CANCELLED_FEED_WINDOW_DAYS))` with `CANCELLED_FEED_WINDOW_DAYS = 30`
# (einundzwanzig-portal/app/Models/MeetupEvent.php).
CANCELLED_FEED_WINDOW_DAYS = 30
TEXT_PROPS = {"SUMMARY", "DESCRIPTION", "LOCATION", "COMMENT", "NAME", "X-WR-CALNAME", "X-WR-CALDESC", "CATEGORIES"}

NORMALIZATIONS = {
    "ics-event-level": "ICS bodies compared as sets: VEVENTs keyed by UID (order ignored), properties by name "
                       "(order ignored), parameters sorted and unquoted, TEXT values unescaped; an event on one "
                       "side only is one difference",
    "ics-dtstamp": "VEVENT DTSTAMP ignored: the generator stamps the render time (spatie Components\\Event::__construct)",
    "ics-prodid": "VCALENDAR PRODID ignored: RFC 5545 3.7.3 names the product that created the object, so OLD "
                  "(spatie/icalendar-generator) and NEW differ by definition",
    "ics-now-crossing": "ICS VEVENT on one side only whose feed boundary (DTSTART, for STATUS:CANCELLED DTSTART + "
                        f"{CANCELLED_FEED_WINDOW_DAYS} days) lies between the start of the request that has it and "
                        "the end of the request that lacks it: the event crossed OLD's `start >= now()` between the "
                        "two requests (measured 2026-12-02, meetup-event-4138 at 18:00 Europe/Berlin); reported as "
                        "info, not as a difference. The other direction, or a boundary outside that span, still diffs",
    "ics-noop-transition": "ICS VTIMEZONE STANDARD/DAYLIGHT with TZOFFSETFROM == TZOFFSETTO: DTSTART -> <no-op>; "
                           "the transition changes nothing and OLD stamps it with the current time of day",
}


def unfold(text: str) -> list[str]:
    lines: list[str] = []
    for raw in text.replace("\r\n", "\n").split("\n"):
        if raw.startswith((" ", "\t")) and lines:
            lines[-1] += raw[1:]
        elif raw:
            lines.append(raw)
    return lines


def parse(text: str):
    """Component tree {name, props: [[name-with-params, value]], children}. Nothing dropped here."""
    root = {"name": "ROOT", "props": [], "children": []}
    stack = [root]
    for line in unfold(text):
        name, _, value = line.partition(":")
        upper = name.upper()
        if upper == "BEGIN":
            node = {"name": value.upper(), "props": [], "children": []}
            stack[-1]["children"].append(node)
            stack.append(node)
        elif upper == "END":
            if len(stack) > 1:
                stack.pop()
        else:
            stack[-1]["props"].append([name, value])
    return root


def unescape_text(value: str) -> str:
    out, i = [], 0
    while i < len(value):
        ch = value[i]
        if ch == "\\" and i + 1 < len(value):
            nxt = value[i + 1]
            out.append("\n" if nxt in "nN" else nxt)
            i += 2
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def render(raw_name: str, value: str):
    """('DTSTART', 'TZID=Europe/Berlin:20270912T180000'): name upper, params sorted, TEXT unescaped."""
    parts = raw_name.split(";")
    name = parts[0].strip().upper()
    params = []
    for p in parts[1:]:
        key, _, val = p.partition("=")
        params.append(f"{key.strip().upper()}={val.strip().strip(chr(34))}")
    shown = unescape_text(value) if name in TEXT_PROPS else value
    return name, (";".join(sorted(params)) + ":" + shown) if params else shown


def _props(node, dropped=frozenset()):
    out: dict[str, list[str]] = {}
    for raw_name, value in node["props"]:
        name, shown = render(raw_name, value)
        if name not in dropped:
            out.setdefault(name, []).append(shown)
    return {k: sorted(v) for k, v in out.items()}


def _transitions(tz):
    rows = []
    for child in tz["children"]:
        if child["name"] not in ("STANDARD", "DAYLIGHT"):
            continue
        props = {k: v[0] for k, v in _props(child).items()}
        start = props.get("DTSTART")
        if props.get("TZOFFSETFROM") is not None and props.get("TZOFFSETFROM") == props.get("TZOFFSETTO"):
            start = "<no-op>"
        rows.append(f"{child['name']} {start} {props.get('TZOFFSETFROM')}->{props.get('TZOFFSETTO')}")
    return sorted(rows)


def view(text: str):
    """What is compared: {calendars, calendar, timezones, events, duplicates}."""
    tree = parse(text)
    calendars = [c for c in tree["children"] if c["name"] == "VCALENDAR"]
    out = {"calendars": len(calendars), "calendar": {}, "timezones": {}, "events": {}, "duplicates": {}}
    if not calendars:
        return out
    cal = calendars[0]
    out["calendar"] = _props(cal, DROPPED_CALENDAR_PROPS)
    for child in cal["children"]:
        if child["name"] == "VTIMEZONE":
            tzid = (_props(child).get("TZID") or ["<no-tzid>"])[0]
            out["timezones"][tzid] = _transitions(child)
        elif child["name"] == "VEVENT":
            props = _props(child, DROPPED_EVENT_PROPS)
            uid = (props.get("UID") or [f"<no-uid #{len(out['events'])}>"])[0]
            if uid in out["events"]:
                out["duplicates"][uid] = out["duplicates"].get(uid, 1) + 1
            out["events"][uid] = props
    return out


_STAMP = re.compile(r"^(\d{8}T\d{6})(Z?)$")


def feed_boundary(props):
    """The instant (UTC epoch) at which OLD's feed drops this event, or None when DTSTART is not a date-time."""
    raw = (props.get("DTSTART") or [None])[0]
    if raw is None:
        return None
    params, _, value = raw.rpartition(":") if ":" in raw else ("", "", raw)
    m = _STAMP.match(value)
    if not m:
        return None
    moment = dt.datetime.strptime(m.group(1), "%Y%m%dT%H%M%S")
    tzid = next((p.split("=", 1)[1] for p in params.split(";") if p.startswith("TZID=")), None)
    if m.group(2):
        moment = moment.replace(tzinfo=dt.timezone.utc)
    elif tzid:
        try:
            moment = moment.replace(tzinfo=ZoneInfo(tzid))
        except (ZoneInfoNotFoundError, ValueError):
            return None
    else:
        return None  # floating time: no instant
    if (props.get("STATUS") or [""])[0].upper() == "CANCELLED":
        moment += dt.timedelta(days=CANCELLED_FEED_WINDOW_DAYS)
    return moment.timestamp()


def crossed_now(props, present, absent):
    """present/absent: (t0, t1) of the request that has / lacks the event. True when the event can have
    crossed the feed boundary between them: present.t0 <= boundary < absent.t1."""
    boundary = feed_boundary(props)
    return boundary is not None and present[0] <= boundary < absent[1]


def _one(values):
    if values is None:
        return None
    return values[0] if len(values) == 1 else values


def _prop_diffs(prefix, left, right):
    for name in sorted(set(left) | set(right)):
        a, b = left.get(name), right.get(name)
        if a == b:
            continue
        detail = "missing on right" if b is None else "missing on left" if a is None else "value"
        yield f"{prefix}.{name}", detail, _one(a), _one(b)


def compare(text_left: str, text_right: str, windows=None):
    """Yield (path, detail, left, right) for every event-level difference.

    windows: ((left t0, left t1), (right t0, right t1)) of the two requests. With it, an event on one side
    only that crossed the feed boundary between them (crossed_now) is yielded with detail "crossed now"
    instead of "missing on ..."; the diff engine reports that as info."""
    vl, vr = view(text_left), view(text_right)
    if vl["calendars"] != vr["calendars"]:
        yield "VCALENDAR", f"calendar count {vl['calendars']} != {vr['calendars']}", vl["calendars"], vr["calendars"]
    yield from _prop_diffs("VCALENDAR", vl["calendar"], vr["calendar"])
    for tzid in sorted(set(vl["timezones"]) | set(vr["timezones"])):
        a, b = vl["timezones"].get(tzid), vr["timezones"].get(tzid)
        if a is None or b is None:
            yield f"VTIMEZONE[{tzid}]", "missing on right" if b is None else "missing on left", tzid if a is not None else None, tzid if b is not None else None
        elif a != b:
            first = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            yield f"VTIMEZONE[{tzid}]", f"transitions differ ({len(a)} vs {len(b)}, first at index {first})", a, b
    for uid in sorted(set(vl["duplicates"]) | set(vr["duplicates"])):
        yield (f"VEVENT[{uid}]", "duplicate UID", vl["duplicates"].get(uid, 1 if uid in vl["events"] else 0),
               vr["duplicates"].get(uid, 1 if uid in vr["events"] else 0))
    for uid in sorted(set(vl["events"]) | set(vr["events"])):
        a, b = vl["events"].get(uid), vr["events"].get(uid)
        if a is None or b is None:
            summary = (a or b).get("SUMMARY")
            detail = "missing on right" if b is None else "missing on left"
            if windows is not None:
                present, absent = (windows[0], windows[1]) if b is None else (windows[1], windows[0])
                if crossed_now(a or b, present, absent):
                    detail = "crossed now"
            yield f"VEVENT[{uid}]", detail, _one(summary) if a else None, _one(summary) if b else None
        else:
            yield from _prop_diffs(f"VEVENT[{uid}]", a, b)
