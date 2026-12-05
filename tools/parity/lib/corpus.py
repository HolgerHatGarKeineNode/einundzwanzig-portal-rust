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
  body    "compare" | "html-redesign" (body skipped when OLD answers text/html: an HTML
          page is a redesign, compared by page-level checks; status and headers stay strict)

build() takes run-scoped extras from the harness: the Verein gate token, the image
fixture paths (relative to OLD's storage/app) and the flag files OLD serves.
"""

from __future__ import annotations

import calendar
import datetime as dt
from urllib.parse import quote, urlencode

from .images import OLD_GLIDE_PARAMS

JSON = {"Accept": "application/json"}
LONG_SEARCH = "a" * 1000
# {country:code} segments no country carries: an unused code and a language code (see _country_segments).
NOT_FOUND_SEGMENTS = {"unknown": "zz", "language-code": "en"}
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

    def add(self, rid, route, target, headers=None, method="GET", kind="read", body="compare"):
        if rid in self.ids:
            raise ValueError(f"duplicate corpus id {rid}")
        self.ids.add(rid)
        self.requests.append({"id": rid, "route": route, "method": method, "target": target,
                              "headers": dict(JSON if headers is None else headers), "kind": kind, "body": body})

    def header_variants(self, rid, route, target):
        for name, headers in HEADER_VARIANTS.items():
            self.add(f"{rid}#{name}", route, target, headers)


def _q(path, params):
    return path + ("?" + urlencode(params, doseq=True, quote_via=quote) if params else "")


def _last_sunday(year, month):
    last = calendar.monthrange(year, month)[1]
    day = dt.date(year, month, last)
    return day - dt.timedelta(days=(day.weekday() - 6) % 7)


def build(sql, today: dt.date, extras=None):
    """sql(query) -> list of rows (tuples of strings). Returns the request list.

    extras: {"gate_token": str, "image_fixtures": [path under storage/app], "flag_files": set of names}."""
    extras = extras or {}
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
            if key == "countries":
                codes = [r[0] for r in sql("select code from countries order by id limit 2")]
                b.add(f"{key}?selected=codes-array", route, _q(path, {"selected[]": codes + ["CH"]}))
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
    # The course with the most dates: its event list carries from_iso/to_iso (OLD 593480a, issue #145).
    dated_course = one("select course_id from course_events group by course_id order by count(*) desc, course_id limit 1")
    if dated_course:
        b.add("courses/with-events", "GET|HEAD api/courses/{course}", f"/api/courses/{dated_course}")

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
        # Carbon::parse() edges (MeetupEventController::__invoke): OLD accepts them, a strict Y-m-d parser would 400.
        "leap-day": f"{today.year + (4 - today.year % 4) % 4}-02-29",
        "feb-overflow": f"{today.year + 1}-02-30",
        "datetime": f"{today.isoformat()}T18:00:00",
        "relative": "tomorrow",
        "year-only": str(today.year),
    }
    for name, value in dates.items():
        if value:
            b.add(f"meetup-events/{{date}}={name}", "GET|HEAD api/meetup-events/{date}", f"/api/meetup-events/{quote(value)}")
    _meetup_event_filters(b, sql, one, today)

    # --- change feed: walk the whole chain from 0, plus odd cursors -----------
    route = "GET|HEAD api/changes"
    b.add("changes?chain-from-0", route, _q("/api/changes", {"since": 0}), kind="chain")
    b.add("changes?chain-from-0-limit-7", route, _q("/api/changes", {"since": 0, "limit": 7}), kind="chain")
    max_seq = one("select max(id) from api_changes")
    min_seq = one("select min(id) from api_changes")
    cursors = {"absent": None, "latest": max_seq, "beyond-latest": int(max_seq) + 1000 if max_seq else None,
               "mid": (int(min_seq) + int(max_seq)) // 2 if max_seq else None, "negative": -1,
               "fractional": "1.5", "non-numeric": "abc", "iso-recent": f"{today.isoformat()}T00:00:00Z",
               "iso-expired": "2000-01-01T00:00:00Z", "empty": "",
               "below-oldest": int(min_seq) - 1 if min_seq and int(min_seq) > 1 else None}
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

    # OAuth discovery documents (laravel/mcp's Registrar::oauthRoutes): P6 ports MCP and its OAuth server, so they
    # are back in the corpus. /docs/api.json stays out (exclusions.json).
    for doc in ("oauth-protected-resource", "oauth-authorization-server"):
        b.add(f"well-known:{doc}", f"GET|HEAD .well-known/{doc}", f"/.well-known/{doc}")
        b.add(f"well-known:{doc}#html", f"GET|HEAD .well-known/{doc}", f"/.well-known/{doc}", {"Accept": "text/html"})
        for path in ("mcp", "mcp/nested"):
            b.add(f"well-known:{doc}/{path}", f"GET|HEAD .well-known/{doc}/{{path}}", f"/.well-known/{doc}/{path}")

    # --- legacy redirects, anonymous ------------------------------------------
    country = one("select code from countries order by id limit 1")
    b.add("redirect:/", "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS|QUERY /", "/", {})
    for code_name, code in _country_segments(country):
        for suffix, route in (("venues", "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS|QUERY {country:code}/venues"),
                              ("settings", "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS|QUERY {country:code}/settings"),
                              ("meetup/overview", "GET|HEAD {country:code}/meetup/overview"),
                              ("meetup/world", "GET|HEAD {country:code}/meetup/world"),
                              ("meetup/meetup-events", "GET|HEAD {country:code}/meetup/meetup-events")):
            # A segment no country carries is OLD's 404 page, a web error page like the fallback's.
            not_found = code_name in NOT_FOUND_SEGMENTS and suffix != "settings"
            b.add(f"redirect:{{country}}/{suffix}={code_name}", route, f"/{code}/{suffix}", {},
                  body="html-redesign" if not_found else "compare")

    b.add("redirect:/dashboard", "GET|HEAD dashboard", "/dashboard", {})
    b.add("redirect:/dashboard#json", "GET|HEAD dashboard", "/dashboard")

    _ics(b, sql, one, country)
    _verein_gate(b, extras.get("gate_token"))
    _images(b, sql, extras.get("image_fixtures") or [])
    _flags(b, sql, extras.get("flag_files"))
    _error_pages(b)
    _public_files(b, extras.get("bitfest_files") or [])

    return b.requests


def _country_segments(country):
    """The {country:code} segment: a dump code in lower and upper case (OLD resolves both), and since OLD 593480a
    (df01b49, Route::bind('country')) the 404 for a segment no country carries: an unused code and a language code
    (/en/..., the case measured on production). The settings redirect binds no country and still redirects."""
    segments = list(NOT_FOUND_SEGMENTS.items())
    if country:
        segments = [("first", country), ("upper", country.upper())] + segments
    return segments


def _meetup_event_filters(b, sql, one, today):
    """ListMeetupEventsRequest (OLD 593480a, issue #163) on the bare list and the month path: meetup_id (scalar,
    comma list, array), country (case-insensitive), from (Y-m-d or `today`), to, upcoming, and the JSON 422 for an
    invalid value or an unknown parameter, whatever the Accept header says."""
    busy = [r[0] for r in sql("select meetup_id from meetup_events group by meetup_id "
                              "order by count(*) desc, meetup_id limit 2")]
    if not busy:
        return
    first = one("select to_char(min(start), 'YYYY-MM-DD') from meetup_events")
    busy_month = one("select to_char(date_trunc('month', start), 'YYYY-MM-DD') from meetup_events "
                     "group by 1 order by count(*) desc, 1 limit 1")
    country = one("select lower(k.code) from meetup_events e join meetups m on m.id = e.meetup_id "
                  "join cities c on c.id = m.city_id join countries k on k.id = c.country_id "
                  "group by lower(k.code) order by count(*) desc, lower(k.code) limit 1")
    with_links = "from meetup_events where links is not null and json_array_length(links::json) > 1 order by start desc, id"
    linked, linked_month = one(f"select meetup_id {with_links} limit 1"), one(f"select to_char(start, 'YYYY-MM-01') {with_links} limit 1")
    week_ago = (today - dt.timedelta(days=7)).isoformat()
    valid = {
        "meetup_id=scalar": {"meetup_id": busy[0]},
        "meetup_id=csv": {"meetup_id": ",".join(map(str, busy))},
        "meetup_id=csv-padded": {"meetup_id": f" {busy[0]}, ,{busy[-1]} "},
        "meetup_id=array": {"meetup_id[]": busy},
        "meetup_id=missing": {"meetup_id": 2_000_000_000},
        "country=unknown": {"country": "zz"},
        "from=first": {"from": first},
        "from=today": {"from": "today"},
        "from=week-ago": {"from": week_ago},
        "to=today": {"to": today.isoformat()},
        "from+to": {"from": first, "to": week_ago},
        "from=to": {"from": today.isoformat(), "to": today.isoformat()},
        "upcoming=1": {"upcoming": "1"},
        "upcoming=0": {"upcoming": "0"},
        "combo": {"meetup_id": busy[0], "from": first, "to": today.isoformat(), "locale": "en"},
    }
    if country:
        valid |= {"country=lower": {"country": country}, "country=upper": {"country": country.upper()},
                  "combo+country": {"meetup_id": busy[0], "country": country, "upcoming": "1"}}
    if linked:
        valid["links"] = {"meetup_id": linked, "from": first}
    invalid = {
        "limit": {"limit": "1"},
        "unknown+valid": {"meetup_id": busy[0], "page": "2"},
        "meetup_id=abc": {"meetup_id": "abc"},
        "meetup_id=zero": {"meetup_id": "0"},
        "meetup_id=empty": {"meetup_id": ""},
        "country=three-letters": {"country": "deu"},
        "country=digit": {"country": "d1"},
        "country=empty": {"country": ""},
        "from=bad": {"from": "bad"},
        "from=invalid-month": {"from": f"{today.year}-13-01"},
        "from=datetime": {"from": f"{today.isoformat()}T00:00:00"},
        "to-before-from": {"from": today.isoformat(), "to": week_ago},
        "upcoming+from": {"upcoming": "1", "from": today.isoformat()},
        "upcoming=maybe": {"upcoming": "maybe"},
        "upcoming=true": {"upcoming": "true"},
    }
    every = valid | invalid
    route, path = "GET|HEAD api/meetup-events", "/api/meetup-events"
    for name, params in every.items():
        b.add(f"meetup-events?{name}", route, _q(path, params))
    for name in ("limit", "country=three-letters"):
        b.add(f"meetup-events?{name}#no-accept", route, _q(path, invalid[name]), {})
    route = "GET|HEAD api/meetup-events/{date}"
    months = {name: busy_month for name in ("meetup_id=scalar", "meetup_id=csv", "country=lower", "upcoming=1",
                                             "from=week-ago", "to=today", "limit", "country=three-letters",
                                             "to-before-from")}
    if linked:
        months["links"] = linked_month
    for name, month in months.items():
        if month and name in every:
            b.add(f"meetup-events/{{date}}?{name}", route, _q(f"/api/meetup-events/{month}", every[name]))
    if busy_month:
        b.add("meetup-events/{date}?limit#no-accept", route, _q(f"/api/meetup-events/{busy_month}", invalid["limit"]), {})


def _public_files(b, bitfest_files):
    """Files OLD's web server serves from public/ without a route (lib/inventory.py STATIC_ROUTES): robots.txt
    (changed in OLD 593480a), the bitfest deck (new there; its assets are content-hashed, so the harness lists
    them from OLD's public/bitfest), and img/einundzwanzig.png (new there; the logoSquare() fallback)."""
    b.add("public:robots.txt", "GET|HEAD robots.txt", "/robots.txt", {})
    b.add("public:img/einundzwanzig.png", "GET|HEAD img/einundzwanzig.png", "/img/einundzwanzig.png", {})
    if not bitfest_files:
        return
    route = "GET|HEAD bitfest/{path}"
    b.add("public:bitfest/", route, "/bitfest/", {})
    for name in bitfest_files:
        b.add(f"public:bitfest/{name}", route, f"/bitfest/{quote(name)}", {})
    # A file the deck lacks is no static file on either side: both answer it from the fallback route.
    b.add("public:bitfest/missing", "GET|HEAD {fallbackPlaceholder}", "/bitfest/assets/parity-does-not-exist.js", {},
          body="html-redesign")


def _ics(b, sql, one, country):
    """/stream-calendar and the legacy /{country}/meetup/stream-calendar with the query parameters
    DownloadMeetupCalendar reads: meetup, my[], country, language, timezone (inventory 2e)."""
    upcoming = [r[0] for r in sql("select meetup_id from meetup_events where start >= now() and cancelled_at is null "
                                  "group by meetup_id order by count(*) desc, meetup_id limit 2")]
    cancelled = one("select meetup_id from meetup_events where cancelled_at is not null "
                    "and cancelled_at >= now() - interval '30 days' order by id limit 1")
    params = {
        "plain": {},
        "meetup-missing": {"meetup": 2_000_000_000},
        "meetup-nonnumeric": {"meetup": "abc"},
        "my-scalar": {"my": "1"},
        "my-empty-item": {"my[]": [""]},
        "country=de": {"country": "de"},
        "country=DE": {"country": "DE"},
        "country=unknown": {"country": "zz"},
        "country=sanitized": {"country": "Z;Z\r\nX-EVIL:1"},
        "country=long": {"country": "abcdefghijklmnop"},
        "country=empty": {"country": ""},
        "language=de": {"language": "de"},
        "language=en": {"language": "en"},
        "language=DE": {"language": "DE"},
        "language=unknown": {"language": "xx"},
        "timezone=Europe/Berlin": {"timezone": "Europe/Berlin"},
        "timezone=America/New_York": {"timezone": "America/New_York"},
        "timezone=UTC": {"timezone": "UTC"},
        "timezone=invalid": {"timezone": "Mars/Olympus_Mons"},
        "combo": {"country": "de", "language": "en", "timezone": "America/New_York"},
    }
    if upcoming:
        params["meetup"] = {"meetup": upcoming[0]}
        params["meetup+country=zz"] = {"meetup": upcoming[0], "country": "zz"}
        params["my[]"] = {"my[]": upcoming}
        params["my[]+language=en"] = {"my[]": upcoming, "language": "en", "timezone": "Europe/Berlin"}
    if cancelled:
        params["meetup=with-cancelled"] = {"meetup": cancelled}
    for name, query in params.items():
        b.add(f"stream-calendar?{name}", "GET|HEAD stream-calendar", _q("/stream-calendar", query), {}, body="html-redesign")
    legacy = "GET|HEAD {country:code}/meetup/stream-calendar"
    for code_name, code in _country_segments(country):
        if code:
            b.add(f"{{country}}/stream-calendar={code_name}", legacy, f"/{code}/meetup/stream-calendar", {}, body="html-redesign")
    if country:
        for name in ("country=de", "combo", "timezone=America/New_York"):
            b.add(f"{{country}}/stream-calendar?{name}", legacy, _q(f"/{country}/meetup/stream-calendar", params[name]),
                  {}, body="html-redesign")


def _verein_gate(b, token):
    """VereinGateToken: Bearer = VEREIN_GATE_TOKEN (the harness sets a random one per run on both apps)."""
    route, path = "GET|HEAD api/verein/gated-meetups", "/api/verein/gated-meetups"
    b.add("verein/gated-meetups#no-token", route, path)
    b.add("verein/gated-meetups#no-token-no-accept", route, path, {}, body="html-redesign")
    b.add("verein/gated-meetups#wrong-token", route, path, {**JSON, "Authorization": "Bearer parity-wrong-token"})
    if not token:
        return
    good = {**JSON, "Authorization": f"Bearer {token}"}
    b.add("verein/gated-meetups#token", route, path, good)
    b.add("verein/gated-meetups#token-lowercase-scheme", route, path, {**JSON, "Authorization": f"bearer {token}"})
    b.add("verein/gated-meetups#token-with-suffix", route, path, {**JSON, "Authorization": f"Bearer {token}x"})
    b.add("verein/gated-meetups#token-no-accept", route, path, {"Authorization": f"Bearer {token}"})
    for value in ("1", "true", "0", "false", ""):
        b.add(f"verein/gated-meetups?leaders_only={value or 'present'}#token", route, _q(path, {"leaders_only": value}), good)


def _images(b, sql, fixtures):
    """/img and /img-public with the only parameter set OLD generates (images.OLD_GLIDE_PARAMS)."""
    query = urlencode(OLD_GLIDE_PARAMS)
    media = [f"public/{r[0]}/{r[1]}" for r in sql(
        "select id, file_name from media where model_type = 'App\\Models\\Meetup' and collection_name = 'logo' "
        "order by id limit 2")]
    targets = {f"fixture:{p.rsplit('/', 1)[-1]}": p for p in fixtures}
    # logoSquare() fallback (the file is not in OLD's storage/app: 404) and dump media paths (files absent
    # from the dump, so normally 404 on both sides).
    targets["logo-fallback"] = "img/einundzwanzig.png"
    targets.update({f"media#{i}": p for i, p in enumerate(media)})
    if fixtures:
        folder = fixtures[0].rsplit("/", 1)[0]
        targets["missing"] = f"{folder}/does-not-exist.png"
        targets["traversal"] = f"{folder}/../{fixtures[0]}"
    for prefix in ("img", "img-public"):
        for name, path in targets.items():
            b.add(f"{prefix}/{name}", f"GET|HEAD {prefix}/{{path}}", f"/{prefix}/{quote(path)}?{query}", {},
                  body="html-redesign")


def _flags(b, sql, flag_files):
    """A sample of public/vendor/blade-flags/country-{code}.svg: dump codes, one code without a file, one wrong case."""
    route = "GET|HEAD vendor/blade-flags/{flag}"
    codes = [r[0] for r in sql("select code from countries order by id")]
    files = flag_files if flag_files is not None else {f"country-{c}.svg" for c in codes}
    present = [c for c in codes if f"country-{c}.svg" in files][:5]
    absent = next((c for c in codes if f"country-{c}.svg" not in files), "zz")
    names = [f"country-{c}.svg" for c in present] + [f"country-{absent}.svg"]
    if present:
        names.append(f"country-{present[0].upper()}.svg")
    for name in dict.fromkeys(names):
        b.add(f"flag:{name}", route, f"/vendor/blade-flags/{name}", {}, body="html-redesign")


def _error_pages(b):
    """error/{code} (abort(400..599, else 404)) and the fallback route. 429 is left out on purpose:
    it would count as a throttled response, and that counter must only ever mean the limiter."""
    route = "GET|HEAD error/{code}"
    for code in ("400", "401", "403", "404", "418", "419", "500", "503", "599", "399", "600", "000"):
        b.add(f"error/{code}", route, f"/error/{code}", {}, body="html-redesign")
    for code in ("404", "500", "503"):
        b.add(f"error/{code}#json", route, f"/error/{code}")
    fallback = "GET|HEAD {fallbackPlaceholder}"
    b.add("fallback", fallback, "/parity-no-such-page", {}, body="html-redesign")
    b.add("fallback#json", fallback, "/parity-no-such-page")
    b.add("fallback:error/abc", fallback, "/error/abc", {}, body="html-redesign")
    # OLD 593480a removed the password settings page; the path now reaches the fallback (a PUT: no verb).
    b.add("fallback:settings/password", fallback, "/de/settings/password", {}, body="html-redesign")
    b.add("fallback:settings/password#json", fallback, "/de/settings/password")
    b.add("fallback:settings/password#put", fallback, "/de/settings/password", method="PUT")
    b.add("up", "GET|HEAD up", "/up", {}, body="html-redesign")
