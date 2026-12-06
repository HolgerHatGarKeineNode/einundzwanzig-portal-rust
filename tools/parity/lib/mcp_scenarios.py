"""MCP and OAuth write scenarios (domain mcp-oauth): the JSON-RPC endpoint POST /mcp with Sanctum identities, every
tool with six calls, the protocol methods, and the OAuth server MCP clients sign in through (metadata, client
registration, the authorization code flow with PKCE, refresh, the transient token cookie, the device code grant,
the token endpoint's errors). The OAuth discovery documents are GET routes and live in the read corpus.

A tool call answers HTTP 200 with a JSON-RPC result whether the tool succeeded or refused (`isError`); the six
calls of a tool therefore mix identities (owner = creator of the fixture meetup, stranger and revoker = users
without roles), name and id lookups, misses and invalid input, and each scenario's DB diff shows what the
calls wrote. The super-admin tools run with the revoker made super admin by an sql step, and once as the
stranger, who must not see them.

Responses are compared with write.mcp_text_expanded: a tool result's JSON text is parsed before the
comparison, so timestamps inside it get the same now-field normalization as any response JSON.
"""

from __future__ import annotations

from .semantic import MCP_ACCEPT

MCP = "route:POST mcp"
FUTURE_START = "2030-05-14 19:00:00"
FUTURE_END = "2030-05-14 22:00:00"
MISSING_ID = 999999999
# laravel/mcp's redirect domains include http://localhost; a loopback callback like a desktop client's.
REDIRECT_URI = "http://localhost:6274/oauth/callback"
DEVICE_CLIENT = "0193a5c4-0000-7000-8000-00000000d001"
DEVICE_GRANT = "urn:ietf:params:oauth:grant-type:device_code"
SIDE_EFFECTS = {"broadcasts": "min:0", "webhooks": "min:0"}


def _http(sid, method, path, body=None, auth=None, status=200, random_keys=(), **extra):
    step = {"id": sid, "method": method, "path": path, "json": body, "auth": auth, "expect_status": status,
            "random_keys": list(random_keys)}
    step.update(extra)
    return step


def _rpc(sid, method, params=None, auth="owner", status=200, **extra):
    body = {"jsonrpc": "2.0", "id": 1, "method": method}
    if params is not None:
        body["params"] = params
    return _http(sid, "POST", "/mcp", body, auth, status, mcp=True, headers={"Accept": MCP_ACCEPT}, **extra)


def _tool(sid, name, arguments=None, auth="owner", status=200):
    return _rpc(sid, "tools/call", {"name": f"{name}-tool", "arguments": arguments if arguments is not None else {}},
                auth, status)


def _sql(sid, sql):
    return {"id": sid, "kind": "sql", "method": "SQL", "path": "", "json": None, "auth": None, "expect_status": 200,
            "random_keys": [], "sql": sql}


def _login(sid, who):
    return {"id": sid, "kind": "login", "method": "LOGIN", "path": "", "json": None, "auth": None,
            "expect_status": 200, "random_keys": [], "flow": "nostr", "as": who, "tamper": False}


def _visit(sid, who, path, status):
    return {"id": sid, "kind": "visit", "method": "VISIT", "path": path, "json": None, "auth": None,
            "expect_status": status, "random_keys": [], "referer": None, "as": who}


def _oauth(sid, who, action, client="{step:register:client_id}", **fields):
    return {"id": sid, "kind": "oauth", "method": "OAUTH", "path": "", "json": None, "auth": None,
            "expect_status": 200, "random_keys": [], "as": who, "client": client, "redirect_uri": REDIRECT_URI,
            "action": action, **fields}


def _transient(sid, who, mcp):
    return {"id": sid, "kind": "transient", "method": "TRANSIENT", "path": "", "json": None, "auth": None,
            "expect_status": 200, "random_keys": [], "as": who, "mcp": mcp}


def _register(sid="register", body=None, status=201):
    body = body if body is not None else {"client_name": "Parity MCP Client", "redirect_uris": [REDIRECT_URI]}
    return _http(sid, "POST", "/oauth/register", body, None, status, random_keys=["client_id"])


def _scenario(name, steps, tables, covers=(MCP,), expect=None):
    return {"id": f"mcp-oauth:{name}", "domain": "mcp-oauth", "covers": list(covers), "steps": steps,
            "tables": tables, "expect": {**SIDE_EFFECTS, **(expect or {})}}


def super_admin_sql(user):
    return (f"insert into model_has_roles (role_id, model_type, model_id) select id, 'App\\Models\\User', {user} "
            f"from roles where name = 'super-admin'")


def protocol_scenarios(ctx):
    return [
        _scenario("protocol", [
            _rpc("initialize", "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                              "clientInfo": {"name": "parity", "version": "1.0"}},
                 random_headers=["mcp-session-id"]),
            _http("initialized", "POST", "/mcp", {"jsonrpc": "2.0", "method": "notifications/initialized"}, "owner",
                  202, mcp=True, headers={"Accept": MCP_ACCEPT}),
            # OLD 593480a's laravel/mcp answers a JSON-RPC error with an HTTP status (HttpTransport::statusCode):
            # method not found 404, internal error 500, any other 400. `"arguments": null` on tools/call is one of
            # them: JsonRpcRequest::toRequest rejects a non-object arguments member with -32602.
            _rpc("initialized-with-id", "notifications/initialized", status=404),
            _rpc("ping", "ping"),
            _rpc("tools-list", "tools/list"),
            _rpc("tools-list-stranger", "tools/list", auth="stranger"),
            _rpc("resources-list", "resources/list"),
            _rpc("prompts-list", "prompts/list"),
            _rpc("unknown-method", "parity/unknown", status=404),
            _rpc("unknown-tool", "tools/call", {"name": "parity-missing-tool", "arguments": {}}, status=400),
            _rpc("unauthenticated", "tools/list", auth=None, status=401),
            _http("get", "GET", "/mcp", None, "owner", 405, headers={"Accept": MCP_ACCEPT}),
            _http("delete", "DELETE", "/mcp", None, "owner", 405, headers={"Accept": MCP_ACCEPT}),
        ], [], covers=(MCP, "route:DELETE mcp")),
        _scenario("protocol-super-admin", [
            _sql("grant", super_admin_sql(ctx["revoker"])),
            _rpc("tools-list", "tools/list", auth="revoker"),
            _rpc("tools-list-owner", "tools/list"),
        ], ["model_has_roles"]),
        # laravel/mcp in OLD 593480a: ValidateOrigin on both mcp routes (a foreign Origin is refused, loopback and
        # APP_URL pass) and ValidateMcpHeaders on POST (protocol 2026-07-28 carries its version in _meta and
        # mirrors version, method and tool name in headers; a legacy message may only name an initialize version).
        # Server::validateProtocolMeta also requires the clientCapabilities member of _meta.
        _scenario("protocol-headers", [
            _post("foreign-origin", _rpc_body("tools/list"), 403, Origin="https://parity-foreign.invalid"),
            _post("loopback-origin", _rpc_body("tools/list"), 200, Origin="http://localhost:6274"),
            _post("legacy-unknown-version", _rpc_body("tools/list"), 400, **{"MCP-Protocol-Version": "1999-01-01"}),
            _post("legacy-latest-version", _rpc_body("tools/list"), 400, **{"MCP-Protocol-Version": MODERN_PROTOCOL}),
            _post("legacy-initialize-version", _rpc_body("tools/list"), 200, **{"MCP-Protocol-Version": "2025-06-18"}),
            _post("modern-tools-list", _rpc_body("tools/list", meta=MODERN_META), 200, **_modern_headers("tools/list")),
            _post("modern-missing-capabilities", _rpc_body("tools/list", meta={PROTOCOL_META_KEY: MODERN_PROTOCOL}), 400,
                  **_modern_headers("tools/list")),
            _post("modern-missing-method", _rpc_body("tools/list", meta=MODERN_META), 400,
                  **{**_modern_headers("tools/list"), "Mcp-Method": ""}),
            _post("modern-name-mismatch", _rpc_body("tools/call", COUNTRIES_CALL, MODERN_META), 400,
                  **_modern_headers("tools/call", "search-meetups-tool")),
            _post("modern-tool-call", _rpc_body("tools/call", COUNTRIES_CALL, MODERN_META), 200,
                  **_modern_headers("tools/call", "list-countries-tool")),
        ], []),
    ]


MODERN_PROTOCOL = "2026-07-28"
PROTOCOL_META_KEY = "io.modelcontextprotocol/protocolVersion"
MODERN_META = {PROTOCOL_META_KEY: MODERN_PROTOCOL, "io.modelcontextprotocol/clientCapabilities": {}}
COUNTRIES_CALL = {"name": "list-countries-tool", "arguments": {}}


def _rpc_body(method, params=None, meta=None):
    params = {**(params or {}), **({"_meta": meta} if meta else {})}
    return {"jsonrpc": "2.0", "id": 1, "method": method, **({"params": params} if params else {})}


def _modern_headers(method, name=None):
    return {"MCP-Protocol-Version": MODERN_PROTOCOL, "Mcp-Method": method, **({"Mcp-Name": name} if name else {})}


def _post(sid, body, status, **headers):
    """A JSON-RPC POST as the owner with extra request headers (Origin, the MCP protocol headers)."""
    return _http(sid, "POST", "/mcp", body, "owner", status, mcp=True, headers={"Accept": MCP_ACCEPT, **headers})


def meetup_scenarios(ctx):
    m, city, name = ctx["meetup"], ctx["city"], ctx["meetup_name"]
    created = "Parity MCP Meetup"
    return [
        _scenario("tool-create-meetup", [
            _tool("create", "create-meetup", {"name": created, "city_id": city, "intro": "Parity intro."}, "stranger"),
            _tool("duplicate", "create-meetup", {"name": created, "city_id": city}, "stranger"),
            _tool("missing-name", "create-meetup", {"city_id": city}, "stranger"),
            _tool("unknown-city", "create-meetup", {"name": "Parity MCP Elsewhere", "city": "Parity Nowhere"}, "stranger"),
            _tool("city-by-name", "create-meetup", {"name": "Parity MCP Named", "city": ctx["city_name"]}, "revoker"),
            _tool("invalid-webpage", "create-meetup", {"name": "Parity MCP Web", "webpage": "not a url"}, "revoker"),
        ], ["meetups", "meetup_user"]),
        _scenario("tool-update-meetup", [
            _tool("by-id", "update-meetup", {"id": m, "intro": "Parity MCP intro."}),
            _tool("by-name", "update-meetup", {"meetup": name, "telegram_link": "https://t.me/parity"}),
            _tool("stranger", "update-meetup", {"id": m, "intro": "Hijacked"}, "stranger"),
            _tool("unknown-name", "update-meetup", {"meetup": "Parity Missing Meetup", "intro": "x"}),
            _tool("unknown-city", "update-meetup", {"id": m, "city_id": MISSING_ID}),
            _tool("invalid-webpage", "update-meetup", {"id": m, "webpage": "not a url"}),
        ], ["meetups"]),
        _scenario("tool-add-meetup-to-mine", [
            _tool("by-id", "add-meetup-to-mine", {"meetup_id": m}, "stranger"),
            _tool("again", "add-meetup-to-mine", {"meetup_id": m}, "stranger"),
            _tool("by-name", "add-meetup-to-mine", {"meetup": name}, "revoker"),
            _tool("unknown-id", "add-meetup-to-mine", {"meetup_id": MISSING_ID}, "stranger"),
            _tool("unknown-name", "add-meetup-to-mine", {"meetup": "Parity Missing Meetup"}, "stranger"),
            _tool("no-arguments", "add-meetup-to-mine", {}, "stranger"),
        ], ["meetup_user"]),
        _scenario("tool-list-my-meetups", [
            _tool("owner", "list-my-meetups"),
            _tool("stranger", "list-my-meetups", auth="stranger"),
            _tool("extra-arguments", "list-my-meetups", {"search": "x"}),
            _tool("add", "add-meetup-to-mine", {"meetup_id": m}, "stranger"),
            _tool("stranger-after-add", "list-my-meetups", auth="stranger"),
            _tool("revoker", "list-my-meetups", auth="revoker"),
            _rpc("null-arguments", "tools/call", {"name": "list-my-meetups-tool", "arguments": None}, "stranger", status=400),
            _tool("unauthenticated", "list-my-meetups", auth=None, status=401),
        ], ["meetup_user"]),
        _scenario("tool-show-my-meetup", [
            _tool("by-id", "show-my-meetup", {"id": m}),
            _tool("by-name", "show-my-meetup", {"meetup": name}),
            _tool("id-as-string", "show-my-meetup", {"id": str(m)}),
            _tool("stranger", "show-my-meetup", {"id": m}, "stranger"),
            _tool("unknown-id", "show-my-meetup", {"id": MISSING_ID}),
            _tool("no-arguments", "show-my-meetup", {}),
        ], []),
    ]


def meetup_event_scenarios(ctx):
    m, e = ctx["meetup"], ctx["event"]
    body = {"meetup_id": m, "start": FUTURE_START, "end": FUTURE_END, "title": "Parity MCP Termin",
            "location": "Parity Hall", "description": "Created over MCP."}
    return [
        _scenario("tool-create-meetup-event", [
            _tool("create", "create-meetup-event", body),
            _tool("by-meetup-name", "create-meetup-event", {**body, "meetup_id": None, "meetup": ctx["meetup_name"],
                                                             "start": "2030-05-21 19:00:00", "end": None}),
            _tool("series", "create-meetup-event", {**body, "start": "2030-06-04 19:00:00", "end": "2030-06-04 22:00:00",
                                                    "recurrence_type": "weekly", "recurrence_interval": 1,
                                                    "recurrence_end_date": "2030-06-25"}),
            _tool("missing-start", "create-meetup-event", {k: v for k, v in body.items() if k != "start"}),
            _tool("invalid-start", "create-meetup-event", {**body, "start": "not a date"}),
            _tool("stranger", "create-meetup-event", body, "stranger"),
        ], ["meetup_events", "meetups"]),
        _scenario("tool-update-meetup-event", [
            _tool("update", "update-meetup-event", {"id": e, "title": "Parity MCP renamed", "location": "Parity Annex"}),
            _tool("links", "update-meetup-event", {"id": e, "links": [{"url": "https://example.org/a", "label": "A"}]}),
            _tool("end-before-start", "update-meetup-event", {"id": e, "start": FUTURE_END, "end": FUTURE_START}),
            _tool("stranger", "update-meetup-event", {"id": e, "title": "Hijacked"}, "stranger"),
            _tool("unknown-id", "update-meetup-event", {"id": MISSING_ID, "title": "x"}),
            _tool("no-id", "update-meetup-event", {"title": "x"}),
        ], ["meetup_events", "meetups"]),
        _scenario("tool-list-my-meetup-events", [
            _tool("owner", "list-my-meetup-events"),
            _tool("stranger", "list-my-meetup-events", auth="stranger"),
            _tool("revoker", "list-my-meetup-events", auth="revoker"),
            _tool("extra-arguments", "list-my-meetup-events", {"meetup": "x"}),
            _tool("create", "create-meetup-event", {"meetup_id": m, "start": FUTURE_START, "title": "Parity MCP Liste"}),
            _tool("owner-after-create", "list-my-meetup-events"),
            _rpc("null-arguments", "tools/call", {"name": "list-my-meetup-events-tool", "arguments": None}, status=400),
            _tool("unauthenticated", "list-my-meetup-events", auth=None, status=401),
        ], ["meetup_events", "meetups"]),
        _scenario("tool-show-my-meetup-event", [
            _tool("owner", "show-my-meetup-event", {"id": e}),
            _tool("id-as-string", "show-my-meetup-event", {"id": str(e)}),
            _tool("stranger", "show-my-meetup-event", {"id": e}, "stranger"),
            _tool("unknown-id", "show-my-meetup-event", {"id": MISSING_ID}),
            _tool("not-a-number", "show-my-meetup-event", {"id": "abc"}),
            _tool("no-arguments", "show-my-meetup-event", {}),
        ], []),
    ]


def city_scenarios(ctx):
    city, country, name = ctx["city"], ctx["country"], "Parity MCP Stadt"
    return [
        _scenario("tool-create-city", [
            _tool("create", "create-city", {"name": name, "country_id": country, "latitude": 52.52, "longitude": 13.405,
                                            "population": 1000}, "stranger"),
            _tool("duplicate", "create-city", {"name": name, "country_id": country}, "stranger"),
            _tool("missing-name", "create-city", {"country_id": country}, "stranger"),
            _tool("unknown-country", "create-city", {"name": "Parity MCP Irgendwo", "country": "Parity Nowhere"}, "stranger"),
            _tool("invalid-latitude", "create-city", {"name": "Parity MCP Breite", "country_id": country,
                                                      "latitude": "north"}, "stranger"),
            _tool("osm", "create-city", {"name": "Parity MCP OSM", "country_id": country, "osm_type": "node",
                                         "osm_id": 123456, "wikidata": "Q64"}, "revoker"),
        ], ["cities"]),
        _scenario("tool-update-city", [
            _tool("enrich", "update-city", {"id": city, "wikidata": "Q1729", "osm_type": "relation", "osm_id": 62422},
                  "stranger"),
            _tool("identity-forbidden", "update-city", {"id": city, "name": "Parity Hijacked"}, "stranger"),
            _tool("by-name", "update-city", {"city": ctx["city_name"], "wikipedia": "de:Parity"}, "stranger"),
            _tool("unknown-name", "update-city", {"city": "Parity Missing City", "wikidata": "Q1"}, "stranger"),
            _tool("unknown-id", "update-city", {"id": MISSING_ID, "wikidata": "Q1"}, "stranger"),
            _tool("invalid-latitude", "update-city", {"id": city, "latitude": "north"}, "stranger"),
        ], ["cities"]),
        _scenario("tool-list-my-cities", [
            _tool("stranger-before", "list-my-cities", auth="stranger"),
            _tool("owner", "list-my-cities"),
            _tool("create", "create-city", {"name": name, "country_id": country}, "stranger"),
            _tool("stranger-after", "list-my-cities", auth="stranger"),
            _tool("revoker", "list-my-cities", auth="revoker"),
            _tool("extra-arguments", "list-my-cities", {"search": "x"}, "stranger"),
            _rpc("null-arguments", "tools/call", {"name": "list-my-cities-tool", "arguments": None}, "stranger", status=400),
            _tool("unauthenticated", "list-my-cities", auth=None, status=401),
        ], ["cities"]),
        _scenario("tool-show-my-city", [
            _tool("create", "create-city", {"name": name, "country_id": country}, "stranger"),
            _tool("by-name", "show-my-city", {"city": name}, "stranger"),
            _tool("by-id", "show-my-city", {"id": "{step:create:result.content.0.text.id}"}, "stranger"),
            _tool("not-mine", "show-my-city", {"id": city}, "stranger"),
            _tool("unknown-name", "show-my-city", {"city": "Parity Missing City"}, "stranger"),
            _tool("no-arguments", "show-my-city", {}, "stranger"),
            _tool("other-user", "show-my-city", {"city": name}, "revoker"),
        ], ["cities"]),
    ]


def lecturer_scenarios(ctx):
    lecturer, name = ctx["lecturer"], "Parity MCP Referent"
    own = _sql("own-lecturer", f"update lecturers set created_by = {ctx['stranger']} where id = {lecturer}")
    return [
        _scenario("tool-create-lecturer", [
            _tool("create", "create-lecturer", {"name": name, "subtitle": "Parity", "intro": "Intro.",
                                                "website": "https://example.org/referent"}, "stranger"),
            _tool("duplicate", "create-lecturer", {"name": name}, "stranger"),
            _tool("missing-name", "create-lecturer", {"subtitle": "x"}, "stranger"),
            _tool("invalid-website", "create-lecturer", {"name": "Parity MCP Web", "website": "not a url"}, "stranger"),
            _tool("active-string", "create-lecturer", {"name": "Parity MCP Aktiv", "active": "yes"}, "stranger"),
            _tool("lightning", "create-lecturer", {"name": "Parity MCP Blitz", "lightning_address": "parity@example.org",
                                                   "nostr": "npub1parity"}, "revoker"),
        ], ["lecturers"]),
        _scenario("tool-update-lecturer", [
            own,
            _tool("by-id", "update-lecturer", {"id": lecturer, "subtitle": "Parity MCP"}, "stranger"),
            _tool("by-name", "update-lecturer", {"lecturer": ctx["lecturer_name"], "intro": "Parity intro."}, "stranger"),
            _tool("not-mine", "update-lecturer", {"id": lecturer, "subtitle": "Hijacked"}, "revoker"),
            _tool("unknown-name", "update-lecturer", {"lecturer": "Parity Missing Lecturer"}, "stranger"),
            _tool("invalid-website", "update-lecturer", {"id": lecturer, "website": "not a url"}, "stranger"),
            _tool("empty-name", "update-lecturer", {"id": lecturer, "name": ""}, "stranger"),
        ], ["lecturers"]),
        _scenario("tool-list-my-lecturers", [
            _tool("stranger-before", "list-my-lecturers", auth="stranger"),
            own,
            _tool("stranger-after-own", "list-my-lecturers", auth="stranger"),
            _tool("create", "create-lecturer", {"name": name}, "stranger"),
            _tool("stranger-after-create", "list-my-lecturers", auth="stranger"),
            _tool("owner", "list-my-lecturers"),
            _tool("extra-arguments", "list-my-lecturers", {"search": "x"}, "stranger"),
            _tool("revoker", "list-my-lecturers", auth="revoker"),
            _tool("unauthenticated", "list-my-lecturers", auth=None, status=401),
        ], ["lecturers"]),
        _scenario("tool-show-my-lecturer", [
            own,
            _tool("by-id", "show-my-lecturer", {"id": lecturer}, "stranger"),
            _tool("by-name", "show-my-lecturer", {"lecturer": ctx["lecturer_name"]}, "stranger"),
            _tool("not-mine", "show-my-lecturer", {"id": lecturer}, "revoker"),
            _tool("unknown-id", "show-my-lecturer", {"id": MISSING_ID}, "stranger"),
            _tool("unknown-name", "show-my-lecturer", {"lecturer": "Parity Missing Lecturer"}, "stranger"),
            _tool("no-arguments", "show-my-lecturer", {}, "stranger"),
        ], ["lecturers"]),
    ]


def course_scenarios(ctx):
    course, lecturer = ctx["course"], ctx["lecturer"]
    own = _sql("own-course", f"update courses set created_by = {ctx['stranger']} where id = {course}")
    event = {"course_id": course, "city_id": ctx["city"], "location": "Parity Hall", "from": FUTURE_START,
             "to": FUTURE_END, "link": "https://example.org/kurs-termin"}
    return [
        _scenario("tool-create-course", [
            _tool("create", "create-course", {"name": "Parity MCP Kurs", "lecturer_id": lecturer,
                                              "description": "Parity."}, "stranger"),
            _tool("lecturer-by-name", "create-course", {"name": "Parity MCP Kurs 2", "lecturer": ctx["lecturer_name"]},
                  "stranger"),
            _tool("missing-name", "create-course", {"lecturer_id": lecturer}, "stranger"),
            _tool("unknown-lecturer", "create-course", {"name": "Parity MCP Kurs 3", "lecturer": "Parity Nobody"},
                  "stranger"),
            _tool("missing-lecturer-id", "create-course", {"name": "Parity MCP Kurs 4", "lecturer_id": MISSING_ID},
                  "stranger"),
            _tool("no-lecturer", "create-course", {"name": "Parity MCP Kurs 5"}, "revoker"),
        ], ["courses"]),
        _scenario("tool-update-course", [
            own,
            _tool("by-id", "update-course", {"id": course, "description": "Parity MCP description."}, "stranger"),
            _tool("by-name", "update-course", {"course": ctx["course_name"], "description": "Parity, by name."},
                  "stranger"),
            _tool("not-mine", "update-course", {"id": course, "description": "Hijacked"}, "revoker"),
            _tool("unknown-name", "update-course", {"course": "Parity Missing Course"}, "stranger"),
            _tool("unknown-lecturer", "update-course", {"id": course, "lecturer_id": MISSING_ID}, "stranger"),
            _tool("empty-name", "update-course", {"id": course, "name": ""}, "stranger"),
        ], ["courses"]),
        _scenario("tool-list-my-course-events", [
            _tool("stranger-before", "list-my-course-events", auth="stranger"),
            own,
            _tool("create", "create-course-event", event, "stranger"),
            _tool("stranger-after", "list-my-course-events", auth="stranger"),
            _tool("by-course", "list-my-course-events", {"course_id": course}, "stranger"),
            _tool("other-course", "list-my-course-events", {"course_id": MISSING_ID}, "stranger"),
            _tool("owner", "list-my-course-events"),
            _tool("course-id-string", "list-my-course-events", {"course_id": str(course)}, "stranger"),
        ], ["courses", "course_events"]),
        _scenario("tool-create-course-event", [
            own,
            _tool("create", "create-course-event", event, "stranger"),
            _tool("course-by-name", "create-course-event", {**event, "course_id": None, "course": ctx["course_name"],
                                                            "city_id": None, "city": ctx["city_name"]}, "stranger"),
            _tool("missing-link", "create-course-event", {k: v for k, v in event.items() if k != "link"}, "stranger"),
            _tool("to-before-from", "create-course-event", {**event, "from": FUTURE_END, "to": FUTURE_START}, "stranger"),
            _tool("osm", "create-course-event", {**event, "osm_type": "node", "osm_id": 42, "osm_lat": 52.5,
                                                 "osm_lon": 13.4}, "stranger"),
            # Last: the app refuses a foreign course (the PHP portal added the date, docs/deviations.md).
            _tool("not-mine", "create-course-event", event, "revoker"),
        ], ["courses", "course_events"]),
        _scenario("tool-update-course-event", [
            own,
            _tool("create", "create-course-event", event, "stranger"),
            _tool("update", "update-course-event", {"id": "{step:create:result.content.0.text.id}",
                                                    "location": "Parity Annex"}, "stranger"),
            _tool("not-mine", "update-course-event", {"id": "{step:create:result.content.0.text.id}",
                                                      "location": "Hijacked"}, "revoker"),
            _tool("invalid-link", "update-course-event", {"id": "{step:create:result.content.0.text.id}",
                                                          "link": "not a url"}, "stranger"),
            _tool("unknown-id", "update-course-event", {"id": MISSING_ID, "location": "x"}, "stranger"),
            _tool("no-id", "update-course-event", {"location": "x"}, "stranger"),
            _tool("to-before-from", "update-course-event", {"id": "{step:create:result.content.0.text.id}",
                                                            "from": FUTURE_END, "to": FUTURE_START}, "stranger"),
        ], ["courses", "course_events"]),
    ]


def search_scenarios(ctx):
    def six(tool, terms, extra=None):
        steps = [_tool(f"term-{i}", tool, {"search": term}) for i, term in enumerate(terms)]
        steps.append(_tool("no-arguments", tool, {}))
        if extra:
            steps.append(_tool("extra", tool, extra))
        return steps

    return [
        _scenario("tool-search-meetups", six("search-meetups", [ctx["meetup_name"], "a", "Parity no match", ""],
                                             {"search": 21}), []),
        _scenario("tool-search-cities", six("search-cities", [ctx["city_name"], "Ber", "Parity no match", ""],
                                            {"search": ["x"]}), []),
        _scenario("tool-search-lecturers", six("search-lecturers", [ctx["lecturer_name"], "a", "Parity no match", ""],
                                               {"search": None}), []),
        _scenario("tool-search-courses", six("search-courses", [ctx["course_name"], "Bitcoin", "Parity no match"],
                                             {"user_id": ctx["owner"]}) + [_tool("by-user", "search-courses",
                                                                                 {"search": "", "user_id": MISSING_ID})],
                  []),
        _scenario("tool-list-countries", six("list-countries", ["Deutsch", "de", "Parity no match", ""],
                                             {"search": 49}), []),
        _scenario("tool-list-event-tags", [
            _tool("owner", "list-event-tags"),
            _tool("stranger", "list-event-tags", auth="stranger"),
            _tool("extra-arguments", "list-event-tags", {"search": "x"}),
            _rpc("no-arguments-key", "tools/call", {"name": "list-event-tags-tool"}),
            _rpc("null-arguments", "tools/call", {"name": "list-event-tags-tool", "arguments": None}, status=400),
            _tool("revoker", "list-event-tags", auth="revoker"),
            _tool("unauthenticated", "list-event-tags", auth=None, status=401),
        ], []),
    ]


def super_admin_scenarios(ctx):
    grant = _sql("grant", super_admin_sql(ctx["revoker"]))
    admin = lambda sid, tool, arguments=None: _tool(sid, tool, arguments, "revoker")
    m, city = ctx["meetup"], ctx["city"]
    # A super-admin tool is not registered for anyone else: tools/call answers "Tool [...] not found." (-32602),
    # which OLD 593480a's laravel/mcp sends as HTTP 400.
    return [
        _scenario("tool-super-admin-list-models", [
            _tool("not-admin", "super-admin-list-models", auth="stranger", status=400),
            grant,
            admin("list", "super-admin-list-models"),
            admin("extra-arguments", "super-admin-list-models", {"model": "meetups"}),
            _tool("owner", "super-admin-list-models", status=400),
            admin("again", "super-admin-list-models"),
            _rpc("null-arguments", "tools/call", {"name": "super-admin-list-models-tool", "arguments": None},
                 "revoker", status=400),
            _tool("unauthenticated", "super-admin-list-models", auth=None, status=401),
        ], ["model_has_roles"]),
        _scenario("tool-super-admin-describe-model", [
            _tool("not-admin", "super-admin-describe-model", {"model": "meetups"}, "stranger", status=400),
            grant,
            admin("meetups", "super-admin-describe-model", {"model": "meetups"}),
            admin("users", "super-admin-describe-model", {"model": "users"}),
            admin("class-name", "super-admin-describe-model", {"model": "Meetup"}),
            admin("unknown", "super-admin-describe-model", {"model": "parity_missing"}),
            admin("no-model", "super-admin-describe-model", {}),
        ], ["model_has_roles"]),
        _scenario("tool-super-admin-list-records", [
            _tool("not-admin", "super-admin-list-records", {"model": "meetups"}, "stranger", status=400),
            grant,
            admin("limited", "super-admin-list-records", {"model": "meetups", "limit": 3}),
            admin("filtered", "super-admin-list-records", {"model": "meetups", "filters": {"id": m}}),
            admin("cities", "super-admin-list-records", {"model": "cities", "filters": {"id": city}, "limit": 1}),
            admin("bad-filter", "super-admin-list-records", {"model": "meetups", "filters": {"parity_missing": 1}}),
            admin("unknown", "super-admin-list-records", {"model": "parity_missing"}),
        ], ["model_has_roles"]),
        _scenario("tool-super-admin-show-record", [
            _tool("not-admin", "super-admin-show-record", {"model": "meetups", "id": m}, "stranger", status=400),
            grant,
            admin("meetup", "super-admin-show-record", {"model": "meetups", "id": m}),
            admin("city", "super-admin-show-record", {"model": "cities", "id": city}),
            admin("user", "super-admin-show-record", {"model": "users", "id": ctx["owner"]}),
            admin("missing", "super-admin-show-record", {"model": "meetups", "id": MISSING_ID}),
            admin("unknown-model", "super-admin-show-record", {"model": "parity_missing", "id": 1}),
        ], ["model_has_roles"]),
        _scenario("tool-super-admin-create-record", [
            _tool("not-admin", "super-admin-create-record", {"model": "cities", "attributes": {"name": "x"}}, "stranger", status=400),
            grant,
            admin("city", "super-admin-create-record", {"model": "cities", "attributes": {
                "name": "Parity Admin Stadt", "country_id": ctx["country"], "latitude": 50.1, "longitude": 8.7}}),
            admin("invalid", "super-admin-create-record", {"model": "cities", "attributes": {"latitude": "north"}}),
            admin("forbidden-field", "super-admin-create-record", {"model": "users", "attributes": {
                "name": "Parity Admin User", "password": "parity-secret-password"}}),
            admin("unknown-model", "super-admin-create-record", {"model": "parity_missing", "attributes": {}}),
            admin("no-attributes", "super-admin-create-record", {"model": "cities"}),
        ], ["model_has_roles", "cities", "users"]),
        _scenario("tool-super-admin-update-record", [
            _tool("not-admin", "super-admin-update-record", {"model": "meetups", "id": m,
                                                             "attributes": {"intro": "Hijacked"}}, "stranger", status=400),
            grant,
            admin("meetup", "super-admin-update-record", {"model": "meetups", "id": m,
                                                          "attributes": {"intro": "Parity admin intro."}}),
            admin("city", "super-admin-update-record", {"model": "cities", "id": city, "attributes": {"wikidata": "Q2"}}),
            admin("forbidden-field", "super-admin-update-record", {"model": "users", "id": ctx["owner"],
                                                                   "attributes": {"remember_token": "parity"}}),
            admin("missing", "super-admin-update-record", {"model": "meetups", "id": MISSING_ID,
                                                           "attributes": {"intro": "x"}}),
            admin("invalid", "super-admin-update-record", {"model": "meetups", "id": m,
                                                           "attributes": {"webpage": "not a url"}}),
        ], ["model_has_roles", "meetups", "cities", "users"]),
    ]


def oauth_scenarios(ctx):
    list_meetups = {"jsonrpc": "2.0", "id": 7, "method": "tools/call",
                    "params": {"name": "list-my-meetups-tool", "arguments": {}}}
    token = "route:POST oauth/token"
    authorize = ("route:POST oauth/authorize", token, "route:POST oauth/register", MCP)
    device_client = (f"insert into oauth_clients (id, name, secret, provider, redirect_uris, grant_types, revoked, "
                     f"created_at, updated_at) values ('{DEVICE_CLIENT}', 'Parity Device', null, null, '[]', "
                     f"'[\"{DEVICE_GRANT}\",\"refresh_token\"]', false, '2026-01-01 00:00:00', '2026-01-01 00:00:00')")
    tables = ["oauth_clients", "oauth_auth_codes", "oauth_access_tokens", "oauth_refresh_tokens"]
    guest_authorize = ("/oauth/authorize?response_type=code&client_id={step:register:client_id}"
                       f"&redirect_uri={REDIRECT_URI}&scope=mcp:use"
                       "&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256")
    return [
        _scenario("oauth-register", [
            _register(),
            _register("unnamed", {"redirect_uris": ["https://claude.ai/api/mcp/auth_callback"]}),
            _register("foreign-domain", {"client_name": "x", "redirect_uris": ["https://parity.example/cb"]}, 400),
            _register("custom-scheme", {"client_name": "x", "redirect_uris": ["cursor://callback"]}, 400),
            _register("no-redirect", {"client_name": "x"}, 400),
            _register("bad-logo", {"client_name": "x", "redirect_uris": [REDIRECT_URI], "logo_uri": "ftp://x"}, 400),
            _register("long-name", {"client_name": "x" * 256, "redirect_uris": [REDIRECT_URI]}, 400),
        ], ["oauth_clients"], covers=("route:POST oauth/register",), expect={"inserted": {"oauth_clients": 2}}),
        _scenario("oauth-authorization-code", [
            _register(),
            _login("login", "owner"),
            _oauth("approve", "owner", "approve", exchange=True, mcp=list_meetups),
            # The scopes are granted now: the next authorization is approved without the consent page.
            _oauth("auto-approve", "owner", "approve"),
        ], tables, covers=authorize, expect={"inserted": {"oauth_access_tokens": 2, "oauth_refresh_tokens": 2}}),
        _scenario("oauth-authorization-deny", [
            _register(),
            _login("login", "owner"),
            _oauth("deny", "owner", "deny"),
            _oauth("tampered", "owner", "approve", tamper=True),
        ], tables, covers=("route:DELETE oauth/authorize", "route:POST oauth/authorize", "route:POST oauth/register"),
            expect={"inserted": {"oauth_auth_codes": 0}}),
        _scenario("oauth-authorization-errors", [
            _register(),
            _oauth("plain-pkce", "owner", "approve", query={"code_challenge_method": "plain"}),
            _oauth("foreign-redirect", "owner", "approve", redirect_uri="https://parity.example/cb"),
            _oauth("unknown-client", "owner", "approve", client="0193a5c4-0000-7000-8000-00000000beef"),
            _oauth("no-pkce", "owner", "approve", query={"code_challenge": "", "code_challenge_method": ""}),
            _oauth("bad-scope", "owner", "approve", query={"scope": "mcp:admin"}),
            _oauth("prompt-none-consent", "owner", "approve", query={"prompt": "none"}),
            _http("guest", "GET", guest_authorize, status=401, random_target=True),
            _http("guest-browser", "GET", guest_authorize, status=302, random_target=True,
                  headers={"Accept": "text/html"}),
        ], tables, covers=("route:POST oauth/register",)),
        _scenario("oauth-token-errors", [
            _register(),
            _http("no-grant", "POST", "/oauth/token", {}, status=400),
            _http("unsupported-grant", "POST", "/oauth/token", {"grant_type": "password", "client_id": "x"}, status=400),
            _http("unknown-client", "POST", "/oauth/token", {"grant_type": "authorization_code", "client_id":
                                                             "0193a5c4-0000-7000-8000-00000000beef", "code": "x"},
                  status=401),
            _http("bad-code", "POST", "/oauth/token", {"grant_type": "authorization_code",
                                                       "client_id": "{step:register:client_id}", "code": "x",
                                                       "redirect_uri": REDIRECT_URI, "code_verifier": "x" * 43},
                  status=400),
            _http("bad-refresh", "POST", "/oauth/token", {"grant_type": "refresh_token",
                                                          "client_id": "{step:register:client_id}",
                                                          "refresh_token": "parity"}, status=400),
            _http("client-credentials", "POST", "/oauth/token", {"grant_type": "client_credentials",
                                                                 "client_id": "{step:register:client_id}"}, status=400),
            _http("empty-body", "POST", "/oauth/token", None, status=400),
        ], ["oauth_clients"], covers=(token, "route:POST oauth/register")),
        _scenario("oauth-device", [
            _sql("device-client", device_client),
            _http("code", "POST", "/oauth/device/code", {"client_id": DEVICE_CLIENT, "scope": "mcp:use"},
                  random_keys=["device_code", "user_code", "verification_uri_complete"]),
            _http("poll", "POST", "/oauth/token", {"grant_type": DEVICE_GRANT, "client_id": DEVICE_CLIENT,
                                                   "device_code": "{step:code:device_code}"}, status=400),
            _http("poll-fast", "POST", "/oauth/token", {"grant_type": DEVICE_GRANT, "client_id": DEVICE_CLIENT,
                                                        "device_code": "{step:code:device_code}"}, status=400),
            _http("unknown-code", "POST", "/oauth/token", {"grant_type": DEVICE_GRANT, "client_id": DEVICE_CLIENT,
                                                           "device_code": "parity"}, status=400),
            _http("unknown-client", "POST", "/oauth/device/code", {"client_id": "0193a5c4-0000-7000-8000-00000000beef"},
                  status=401),
            _http("bad-scope", "POST", "/oauth/device/code", {"client_id": DEVICE_CLIENT, "scope": "mcp:admin"},
                  status=400),
            _register(),
            _http("not-a-device-client", "POST", "/oauth/device/code", {"client_id": "{step:register:client_id}"},
                  status=400),
        ], ["oauth_clients", "oauth_device_codes"], covers=("route:POST oauth/device/code", token,
                                                            "route:POST oauth/register")),
        # Passport's laravel_token cookie: the api guard on /mcp takes it with the session's CSRF token.
        _scenario("oauth-transient-token", [
            _login("login", "owner"),
            _transient("refresh", "owner", list_meetups),
            _http("guest", "POST", "/oauth/token/refresh", None, status=419),
        ], [], covers=("route:POST oauth/token/refresh", MCP)),
        # Tokens issued before the run (rows in every clone before the sides run) keep working on either side.
        {**_scenario("oauth-seeded-token", [
            {"id": "use", "kind": "oauth-seeded-token", "method": "OAUTH", "path": "", "json": None, "auth": None,
             "expect_status": 200, "random_keys": [], "mcp": list_meetups},
        ], tables, covers=(token, MCP), expect={"inserted": {"oauth_access_tokens": 1, "oauth_refresh_tokens": 1}}),
         "seeded_token": {"as": "owner", "redirect_uri": REDIRECT_URI}},
        _scenario("oauth-device-authorize", [
            _register(),
            _login("login", "owner"),
            _oauth("approve", "owner", "device-approve"),
            _oauth("deny", "owner", "device-deny"),
            _oauth("tampered", "owner", "device-approve", tamper=True),
            _visit("device-page", "owner", "/oauth/device", 500),
            _visit("device-authorize-page", "owner", "/oauth/device/authorize?user_code=BCDFGHJK", 500),
        ], tables, covers=("route:POST oauth/device/authorize", "route:DELETE oauth/device/authorize",
                           "route:POST oauth/register")),
    ]


def scenarios(ctx):
    return (protocol_scenarios(ctx) + meetup_scenarios(ctx) + meetup_event_scenarios(ctx) + city_scenarios(ctx)
            + lecturer_scenarios(ctx) + course_scenarios(ctx) + search_scenarios(ctx) + super_admin_scenarios(ctx)
            + oauth_scenarios(ctx))
