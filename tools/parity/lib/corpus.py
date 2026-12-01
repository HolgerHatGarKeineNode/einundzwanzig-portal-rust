"""Read-corpus generation (test-strategy section 1.3), P1 scope: anonymous reads.

Every concrete value (ids, search hits, dates, cursors) is derived from the
cloned dump at run time by SQL, never hand-copied, and the generated corpus is
written only into the gitignored work dir.

A request is a dict:
  id      stable string, unique within the corpus
  route   "<methods> <uri>" exactly as in OLD route:list (the inventory key)
  method  HTTP method actually sent
  target  path + query string
  headers extra headers (Host is added by the client)
  kind    "read" | "chain" (chain = follow next_since from the left response)
"""

from __future__ import annotations

import calendar
import datetime as dt
from urllib.parse import quote, urlencode

JSON = {"Accept": "application/json"}
LONG_SEARCH = "a" * 1000
# Public in route:list, but the controller aborts with 401 without a user
# (einundzwanzig-portal app/Http/Controllers/Api/MeetupController.php: abort_unless($user, 401)).
AUTH_IN_CONTROLLER = {"meetup"}
HEADER_VARIANTS = {
    "base": JSON,
    "no-accept": {},
    "lang-de": {**JSON, "Accept-Language": "de"},
    "lang-en": {**JSON, "Accept-Language": "en"},
    "origin": {**JSON, "Origin": "http://parity-origin.invalid"},
}


class Builder:
    def __init__(self):
        self.requests = []
        self.ids = set()

    def add(self, rid, route, target, headers=None, method="GET", kind="read"):
        if rid in self.ids:
            raise ValueError(f"duplicate corpus id {rid}")
        self.ids.add(rid)
        self.requests.append({"id": rid, "route": route, "method": method, "target": target,
                              "headers": dict(JSON if headers is None else headers), "kind": kind})

    def header_variants(self, rid, route, target):
        for name, headers in HEADER_VARIANTS.items():
            self.add(f"{rid}#{name}", route, target, headers)


def _q(path, params):
    return path + ("?" + urlencode(params, doseq=True, quote_via=quote) if params else "")


def _last_sunday(year, month):
    last = calendar.monthrange(year, month)[1]
    day = dt.date(year, month, last)
    return day - dt.timedelta(days=(day.weekday() - 6) % 7)


def build(sql, today: dt.date):
    """sql(query) -> list of rows (tuples of strings). Returns the request list."""
    b = Builder()
    one = lambda q: (sql(q) or [[None]])[0][0]

    # --- list endpoints with search / selected / withDetails ------------------
    lists = {
        "countries": ("GET|HEAD api/countries", "countries", "name"),
        "cities": ("GET|HEAD api/cities", "cities", "name"),
        "courses": ("GET|HEAD api/courses", "courses", "name"),
        "lecturers": ("GET|HEAD api/lecturers", "lecturers", "name"),
        "meetup": ("GET|HEAD api/meetup", "meetups", "name"),
    }
    for key, (route, table, col) in lists.items():
        path = f"/api/{key}"
        b.header_variants(key, route, path)
        if key in AUTH_IN_CONTROLLER:
            # Anonymous calls end in abort_unless($user, 401) before any parameter
            # is read; the full matrix runs once fixture identities exist.
            b.add(f"{key}?search=anonymous", route, _q(path, {"search": "a"}))
            continue
        hit = one(f"select substr({col}, 1, 3) from {table} where length({col}) >= 3 order by id limit 1")
        ids = [r[0] for r in sql(f"select id from {table} order by id limit 3")]
        searches = {"hit": hit, "miss": "zzqx-parity-no-hit", "special": "%_'", "unicode": "Zürich ß 東京", "long": LONG_SEARCH, "empty": ""}
        for name, term in searches.items():
            if term is not None:
                b.add(f"{key}?search={name}", route, _q(path, {"search": term}))
        if ids:
            b.add(f"{key}?selected=array", route, _q(path, {"selected[]": ids}))
            b.add(f"{key}?selected=scalar", route, _q(path, {"selected": ids[0]}))
            b.add(f"{key}?selected=mixed", route, _q(path, {"selected": f"CH,de,{ids[0]}"}))
        b.add(f"{key}?selected=empty", route, _q(path, {"selected": ""}))
        for value in ("1", "0", "false", ""):
            b.add(f"{key}?withDetails={value or 'present'}", route, _q(path, {"withDetails": value}))

    owner = one("select created_by from courses where created_by is not null order by id limit 1")
    if owner:
        b.add("courses?user_id=owner", "GET|HEAD api/courses", _q("/api/courses", {"user_id": owner}))
    b.add("courses?user_id=missing", "GET|HEAD api/courses", _q("/api/courses", {"user_id": 2_000_000_000}))
    b.add("courses?user_id=nonnumeric", "GET|HEAD api/courses", _q("/api/courses", {"user_id": "abc"}))

    # --- show routes: every row, plus a missing and a non-numeric id ----------
    for key, table, route in (("courses", "courses", "GET|HEAD api/courses/{course}"),
                              ("lecturers", "lecturers", "GET|HEAD api/lecturers/{lecturer}")):
        for (row_id,) in sql(f"select id from {table} order by id"):
            b.add(f"{key}/{{row}}#{row_id}", route, f"/api/{key}/{row_id}")
        b.add(f"{key}/missing", route, f"/api/{key}/2000000000")
        b.add(f"{key}/nonnumeric", route, f"/api/{key}/not-a-number")
        b.add(f"{key}/missing#no-accept", route, f"/api/{key}/2000000000", {})

    # --- map / mobile / leaders / misc single-shape endpoints ------------------
    for key in ("meetups", "mobile/meetups", "meetup-leaders", "btc-map-communities", "nostrplebs", "meetup/ical"):
        b.header_variants(key, f"GET|HEAD api/{key}", f"/api/{key}")
    for flag in ("withIntro", "withLogos"):
        for value in ("1", "0", "false", ""):
            b.add(f"meetups?{flag}={value or 'present'}", "GET|HEAD api/meetups", _q("/api/meetups", {flag: value}))
    b.add("meetups?withIntro&withLogos", "GET|HEAD api/meetups", _q("/api/meetups", {"withIntro": "1", "withLogos": "1"}))

    # --- meetup events --------------------------------------------------------
    b.header_variants("meetup-events", "GET|HEAD api/meetup-events", "/api/meetup-events")
    for loc in ("de", "en", "xx"):
        b.add(f"meetup-events?locale={loc}", "GET|HEAD api/meetup-events", _q("/api/meetup-events", {"locale": loc}))
    first_event = one("select to_char(min(start), 'YYYY-MM-DD') from meetup_events")
    next_month = (today.replace(day=1) + dt.timedelta(days=32)).replace(day=1)
    dates = {
        "past": first_event,
        "today": today.isoformat(),
        "future": (today + dt.timedelta(days=400)).isoformat(),
        "month-first": next_month.isoformat(),
        "month-last": (next_month - dt.timedelta(days=1)).isoformat(),
        "dst-spring": _last_sunday(today.year, 3).isoformat(),
        "dst-autumn": _last_sunday(today.year, 10).isoformat(),
        "invalid-month": f"{today.year}-13-45",
        "not-a-date": "not-a-date",
    }
    for name, value in dates.items():
        if value:
            b.add(f"meetup-events/{{date}}={name}", "GET|HEAD api/meetup-events/{date}", f"/api/meetup-events/{quote(value)}")

    # --- change feed: walk the whole chain from 0, plus odd cursors -----------
    route = "GET|HEAD api/changes"
    b.add("changes?chain-from-0", route, _q("/api/changes", {"since": 0}), kind="chain")
    b.add("changes?chain-from-0-limit-7", route, _q("/api/changes", {"since": 0, "limit": 7}), kind="chain")
    max_seq = one("select max(id) from api_changes")
    min_seq = one("select min(id) from api_changes")
    cursors = {"absent": None, "latest": max_seq, "beyond-latest": int(max_seq) + 1000 if max_seq else None,
               "mid": (int(min_seq) + int(max_seq)) // 2 if max_seq else None, "negative": -1,
               "fractional": "1.5", "non-numeric": "abc", "iso-recent": f"{today.isoformat()}T00:00:00Z",
               "iso-expired": "2000-01-01T00:00:00Z", "empty": ""}
    for name, value in cursors.items():
        params = {} if name == "absent" else {"since": "" if value is None else value}
        if name != "absent" and value is None and name != "empty":
            continue
        b.add(f"changes?since={name}", route, _q("/api/changes", params))
    for name, params in {"limit-1": {"limit": 1}, "limit-max": {"limit": 1000}, "limit-over": {"limit": 1001},
                         "limit-zero": {"limit": 0}, "resource-array": {"resource[]": ["city", "meetup"]},
                         "resource-csv": {"resource": "city,meetup"}, "resource-bogus": {"resource[]": ["bogus"]}}.items():
        b.add(f"changes?{name}", route, _q("/api/changes", params))
    b.header_variants("changes", route, "/api/changes")

    # --- OAuth discovery documents (no DB) ------------------------------------
    for doc in ("oauth-authorization-server", "oauth-protected-resource"):
        b.add(f".well-known/{doc}", f"GET|HEAD .well-known/{doc}", f"/.well-known/{doc}")
        b.add(f".well-known/{doc}#no-accept", f"GET|HEAD .well-known/{doc}", f"/.well-known/{doc}", {})
        b.add(f".well-known/{doc}/mcp", f"GET|HEAD .well-known/{doc}/{{path}}", f"/.well-known/{doc}/mcp")

    # --- legacy redirects, anonymous ------------------------------------------
    country = one("select code from countries order by id limit 1")
    b.add("redirect:/", "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS /", "/", {})
    for code_name, code in (("first", country), ("unknown", "zz")):
        if not code:
            continue
        for suffix, route in (("venues", "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS {country:code}/venues"),
                              ("settings", "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS {country:code}/settings"),
                              ("meetup/overview", "GET|HEAD {country:code}/meetup/overview"),
                              ("meetup/world", "GET|HEAD {country:code}/meetup/world"),
                              ("meetup/meetup-events", "GET|HEAD {country:code}/meetup/meetup-events")):
            b.add(f"redirect:{{country}}/{suffix}={code_name}", route, f"/{code}/{suffix}", {})

    # --- ICS ------------------------------------------------------------------
    b.add("stream-calendar", "GET|HEAD stream-calendar", "/stream-calendar", {})
    if country:
        b.add("stream-calendar/{country}", "GET|HEAD {country:code}/meetup/stream-calendar", f"/{country}/meetup/stream-calendar", {})
    b.add("stream-calendar/{country}=unknown", "GET|HEAD {country:code}/meetup/stream-calendar", "/zz/meetup/stream-calendar", {})

    # --- OpenAPI document (owner: part of the contract) -----------------------
    b.add("docs/api.json", "GET|HEAD docs/api.json", "/docs/api.json")

    return b.requests
