"""Write scenarios: fixtures, request sequences and the expectations OLD itself must meet (calibration).

A scenario is a dict:
  id        "<domain>:<name>", unique
  domain    one of write-inventory.json `domains`
  covers    inventory keys of the write operations it exercises (checked by the write-inventory gate)
  steps     requests, sent in order to each side: method, path, json body, auth (a token name of the
            run fixtures or None), expect_status (OLD must answer exactly this; else calibration failure),
            random_keys (response JSON keys whose value is random by design, e.g. a revealed secret).
            A path may reference an earlier response of the SAME side: "{step:<step id>:<dotted path>}"
            (e.g. the id a store returned), so a chain store -> update runs on each side's own ids.
  tables    tables the scenario may touch besides dbstate.ALWAYS_ALLOWED (calibration: OLD touching
            anything else fails the run, so a scenario cannot silently test something other than it says)
  expect    {"inserted": {table: n}} rows OLD must insert, {"untouched": [tables]} OLD must leave alone,
            {"broadcasts": n | "min:n", "webhooks": n | "min:n"} side effects OLD must produce.

Run fixtures (plan_context / fixture_sql) are the same rows in every clone of every scenario: Sanctum
tokens for three users of the dump and the webhook subscription pointed at the local sink with a known
secret. Users and records are chosen by query from the dump, never by a hard-coded id.
"""

from __future__ import annotations

import re

from . import laravel_crypto, mcp_scenarios, sanctum, secp256k1

JSON_FUTURE_START = "2030-05-14 19:00:00"
JSON_FUTURE_END = "2030-05-14 22:00:00"
# OLD 593480a raised the URL fields of the meetup, meetup-event, course-event, lecturer and service forms from
# max:255 to max:2048 (signal: 510). LONG_URL passes only the new limit, TOO_LONG_URL fails it.
LONG_URL = "https://example.org/parity/" + "a" * 300
TOO_LONG_URL = "https://example.org/" + "a" * 2030
LONG_SIGNAL = "https://signal.group/#" + "b" * 400
# What OLD's osm.place-picker hands its form (wire:model osmPlace) after a pick; since OLD 593480a the city forms
# take their coordinates from it.
OSM_PLACE = {"osm_type": "relation", "osm_id": 987654321, "osm_name": "Parity Livewirestadt",
             "osm_address": "Parity Livewirestadt, Parity-Kreis, Deutschland", "osm_lat": 49.7, "osm_lon": 8.4,
             "wikidata": "Q99999998", "wikipedia": "de:Parity Livewirestadt", "population": 2345}

# The course date form's fields as courses.create-edit-events binds them (the stranger's clock).
COURSE_EVENT_FORM = {"fromDate": "2030-05-06", "fromTime": "18:00", "toDate": "2030-05-06", "toTime": "21:00",
                     "location": "Parity Hall", "link": "https://example.org/kurs"}
TOKEN_USERS = ("owner", "stranger", "revoker")
# Fixture rows carry a literal timestamp: every clone must hold byte-identical fixtures (the run checks the
# table hashes), and now() differs between the three INSERTs. Far outside any write window.
FIXTURE_TIMESTAMP = "2026-01-01 00:00:00"
# Fixture users that get a test Nostr identity (users.nostr = npub of secp256k1.secret_from_label(name)), and the
# label of a key no account has yet (appointing it creates the account).
NOSTR_USERS = ("owner", "stranger", "candidate", "board", "service_owner")
FRESH_NOSTR_LABEL = "leader-new"
RETIRED_SLUG = "parity-retired-slug"
# OLD 593480a (362f5dd) keys a BTC Map community by Meetup::stableSlug(), its oldest slug redirect. The redirect
# goes to the first meetup the production filter of /api/btc-map-communities lists (APP_ENV=production:
# community einundzwanzig, a city with simplified_geojson, population and population_date); none, and the
# insert fails on meetup_id null.
BTC_MAP_SLUG = "parity-btc-map-original"
BTC_MAP_MEETUP = """(select m.id from meetups m join cities c on c.id = m.city_id where m.community = 'einundzwanzig'
                     and c.simplified_geojson is not null and c.population is not null
                     and c.population_date is not null order by m.id limit 1)"""


def test_npub(label):
    return secp256k1.npub(secp256k1.secret_from_label(label))


def plan_context(one, rows):
    """Pick fixture records from the dump. one(sql) -> scalar, rows(sql) -> rows."""
    no_roles = "not exists (select 1 from model_has_roles r where r.model_id = u.id and r.model_type = 'App\\Models\\User')"
    meetup = rows(f"""select m.id, m.created_by, m.slug from meetups m join users u on u.id = m.created_by
                      where m.rsvp_enabled and {no_roles}
                        and exists (select 1 from meetup_events e where e.meetup_id = m.id)
                      order by m.id limit 1""")
    if not meetup:
        raise ValueError("no rsvp-enabled meetup with events whose creator has no roles")
    meetup_id, owner, slug = meetup[0]
    users = [r[0] for r in rows(f"""select u.id from users u where {no_roles} and u.id <> {owner}
              and not exists (select 1 from meetup_user mu where mu.user_id = u.id and mu.meetup_id = {meetup_id})
              and not exists (select 1 from meetups m where m.created_by = u.id)
              and u.name is not null order by u.id limit 4""")]
    closed = rows("""select m.id from meetups m where not m.rsvp_enabled
                     and exists (select 1 from meetup_events e where e.meetup_id = m.id) order by m.id limit 1""")
    ctx = {
        "meetup": meetup_id, "owner": owner, "meetup_slug": slug,
        "stranger": users[0], "revoker": users[1], "candidate": users[2], "board": users[3],
        "event": one(f"select max(id) from meetup_events where meetup_id = {meetup_id}"),
        "closed_event": one(f"select max(id) from meetup_events where meetup_id = {closed[0][0]}") if closed else None,
        "country": one("select min(id) from countries where code = 'de'") or one("select min(id) from countries"),
        "city": one("select min(c.id) from cities c join countries k on k.id = c.country_id where k.code = 'de'"),
        "lecturer": one("select min(id) from lecturers"),
        "course": one("select min(id) from courses"),
        "subscription": one("select min(id) from webhook_subscriptions where active and approved_at is not null "
                            "and disabled_at is null and resources::jsonb ? 'meetup-event'"),
        "first_token_id": int(one("select coalesce(max(id), 0) + 1 from personal_access_tokens")),
    }
    # The MCP tools look records up by name (lib/mcp_scenarios.py).
    for record, table in (("meetup", "meetups"), ("city", "cities"), ("lecturer", "lecturers"), ("course", "courses")):
        ctx[f"{record}_name"] = one(f"select name from {table} where id = {ctx[record]}") if ctx[record] else None
    taken = ", ".join(str(ctx[k]) for k in ("owner", "stranger", "revoker", "candidate", "board"))
    service = rows(f"""select s.id, s.created_by, s.slug from self_hosted_services s join users u on u.id = s.created_by
                       where {no_roles} and u.id not in ({taken}) order by s.id limit 1""")
    ctx["service"], ctx["service_owner"], ctx["service_slug"] = service[0] if service else (None, None, None)
    return ctx


BOARD_NPUB = re.compile(r"'board_members'\s*=>\s*\[\s*'(npub1[02-9ac-hj-np-z]+)'")
TAG_EDITOR_NPUB = re.compile(r"'tag_editors'\s*=>\s*\[\s*'(npub1[02-9ac-hj-np-z]+)'")


def board_npub(old_root, pattern=BOARD_NPUB):
    """The first board npub of OLD's config/einundzwanzig.php ('board_members'); BoardGate compares users.nostr
    against that list. The admin scenarios grant it to a logged-in fixture user by an sql step. With
    TAG_EDITOR_NPUB the first of 'tag_editors' (TagEditorGate, the tag moderation screen)."""
    import os

    key = "tag_editors" if pattern is TAG_EDITOR_NPUB else "board_members"
    with open(os.path.join(old_root, "config", "einundzwanzig.php")) as fh:
        m = pattern.search(fh.read())
    if not m:
        raise ValueError(f"no {key} npub in OLD's config/einundzwanzig.php")
    return m.group(1)


def mint_tokens(ctx):
    tokens = {}
    for offset, name in enumerate(TOKEN_USERS):
        plain = sanctum.plaintext()
        tid = ctx["first_token_id"] + offset
        tokens[name] = {"id": tid, "plain": plain, "hash": sanctum.token_hash(plain), "user": ctx[name],
                        "bearer": f"{tid}|{plain}"}
    return tokens


def fixture_sql(ctx, tokens, sink_url, encrypted_secret):
    """The same statements on every clone: tokens, and the subscription pointed at the webhook sink."""
    rows = ", ".join(
        f"({t['id']}, 'App\\Models\\User', {t['user']}, 'parity-write-{name}', '{t['hash']}', '[\"*\"]', null, null, "
        f"'{FIXTURE_TIMESTAMP}', '{FIXTURE_TIMESTAMP}')"
        for name, t in tokens.items())
    sql = [f"INSERT INTO personal_access_tokens (id, tokenable_type, tokenable_id, name, token, abilities, "
           f"last_used_at, expires_at, created_at, updated_at) VALUES {rows};"]
    for name in NOSTR_USERS:
        if ctx.get(name) is not None:
            sql.append(f"UPDATE users SET nostr = '{test_npub(name)}' WHERE id = {ctx[name]};")
    if ctx["subscription"] is not None:
        sql.append(f"UPDATE webhook_subscriptions SET url = '{sink_url}', secret = '{encrypted_secret}', "
                   f"consecutive_failures = 0 WHERE id = {ctx['subscription']};")
    return " ".join(sql)


def encrypted_subscription_secret(secret, app_key):
    return laravel_crypto.encrypt_string(secret, app_key)


def _step(sid, method, path, body=None, auth="owner", status=200, random_keys=(), files=None):
    """files: {form field: upload fixture name (write.upload_fixtures)}; the body then goes as form fields."""
    step = {"id": sid, "method": method, "path": path, "json": body, "auth": auth, "expect_status": status,
            "random_keys": list(random_keys)}
    if files:
        step["files"] = dict(files)
    return step


def _semantic(sid, kind, status=200, **fields):
    return {"id": sid, "kind": kind, "method": kind.upper(), "path": "", "json": None, "auth": None,
            "expect_status": status, "random_keys": [], **fields}


def _login(sid, flow, who, status=200, tamper=False):
    """A browser login with the test key of `who` (lib/semantic.py); 401 = the login was refused."""
    return _semantic(sid, "login", status, flow=flow, **{"as": who}, tamper=tamper)


def _visit(sid, who, path, referer=None, status=302):
    """A plain GET in `who`'s browser session, the same request on both sides (lib/semantic.py)."""
    return _semantic(sid, "visit", status, path=path, referer=referer, **{"as": who})


def _ctx(*values):
    """A select whose row carries plan-context values for the NEW mapping ({step:ctx:rows.0.<n>})."""
    cols = ", ".join("'{}'::text".format(v.replace("'", "''")) if isinstance(v, str) else f"{int(v)}" for v in values)
    return _semantic("ctx", "sql", sql="select 1", query=f"select {cols}")


def _livewire(sid, who, page, component, calls, updates=None, status=200):
    """A Livewire action in `who`'s browser session; calls = [[method, [params]]]. 200 done, 422 validation
    errors, else the HTTP status of the update request."""
    return _semantic(sid, "livewire", status, page=page, component=component, calls=calls, updates=updates or {},
                     **{"as": who})


def login_scenarios(ctx):
    return [
        {"id": "auth:nostr-login", "domain": "auth", "covers": ["livewire:auth.login::loginListener"],
         "steps": [_login("login", "nostr", "owner"),
                   _login("login-tampered", "nostr", "stranger", status=401, tamper=True)],
         "tables": [], "expect": {"broadcasts": 0, "webhooks": 0}},
        {"id": "auth:nostr-login-new-account", "domain": "auth", "covers": ["livewire:auth.login::loginListener"],
         "steps": [_login("login", "nostr", "login-new")],
         "tables": ["users", "blind_indexes"], "expect": {"inserted": {"users": 1}, "broadcasts": 0, "webhooks": 0}},
        {"id": "auth:lnurl-login", "domain": "auth",
         "covers": ["route:GET|HEAD api/lnurl-auth-callback", "route:GET|HEAD auth/complete-lightning/{k1}"],
         "steps": [_login("login", "lnurl", "lnurl-new")],
         # The callback stores a LoginKey, the completion burns it (single use): login_keys ends unchanged.
         "tables": ["users", "blind_indexes", "login_keys"],
         "expect": {"inserted": {"users": 1, "login_keys": 0}, "broadcasts": 0, "webhooks": 0}},
        # The switch stores an allowed choice on the signed-in user (users.lang_country) and redirects back; a value
        # outside lang-country's allowed list only redirects back. The session half is in the feature tests
        # (sessions are excluded from the DB diff).
        {"id": "navigation:lang-country-switch", "domain": "navigation",
         "covers": ["route:GET|HEAD change_lang_country/{lang_country}"],
         "steps": [_visit("switch", "owner", "/change_lang_country/pl-PL", referer="/de/meetup"),
                   _visit("not-allowed", "owner", "/change_lang_country/xx-XX", referer="/de/meetup")],
         "tables": ["users"], "expect": {"broadcasts": 0, "webhooks": 0}},
    ]


def livewire_scenarios(ctx):
    """Livewire-only write operations, driven through OLD's update endpoint (lib/semantic.py); the NEW side
    comes from write-new-mapping.json. Steps on the same page and component share one page load: each posts the
    snapshot the previous step returned, so property updates carry over as in a browser."""
    m = ctx["meetup"]
    rsvp_page = f"/de/meetup/{ctx['meetup_slug']}/event/{ctx['event']}"
    service_body = {"form.name": "Parity Service", "form.type": "other", "form.url_clearnet": "https://example.org/svc",
                    "form.intro": "A parity service."}
    out = [
        {"id": "services:livewire-create", "domain": "services",
         "covers": ["livewire:services.create::save", "livewire:App\\Livewire\\Forms\\ServiceForm::store"],
         # ServiceForm is a Livewire Form object: OLD keys its errors "form.name", NEW plainly "name".
         "old_error_prefix": "form.",
         # no-url: ServiceForm::validateAtLeastOneUrl() adds its error and throws a ValidationException built from
         # an empty validator; measured 2026-12-02, OLD answers 200 with no error key and no redirect, and writes
         # nothing. An unknown `type` is not a step: OLD answers 500 ("nope" is not a valid backing value for enum
         # SelfHostedServiceType) before validation runs, reported, not pinned.
         "steps": [_livewire("missing-name", "stranger", "/de/service-create", "services.create", [["save", []]],
                             {"form.type": "other", "form.url_clearnet": "https://example.org/svc"}, status=422),
                   _livewire("no-url", "stranger", "/de/service-create", "services.create", [["save", []]],
                             {"form.name": "Parity Service", "form.url_clearnet": ""}),
                   _livewire("create", "stranger", "/de/service-create", "services.create", [["save", []]], service_body),
                   _livewire("create-long-url", "stranger", "/de/service-create", "services.create", [["save", []]],
                             {**service_body, "form.name": "Parity Service Lang", "form.url_clearnet": LONG_URL})],
         "tables": ["self_hosted_services"],
         "expect": {"inserted": {"self_hosted_services": 2}, "broadcasts": "min:0", "webhooks": "min:0"}},
        {"id": "meetups:dashboard-my-meetups", "domain": "meetups",
         "covers": ["livewire:dashboard::addMeetup", "livewire:dashboard::removeMeetup"],
         "steps": [_livewire("add", "stranger", "/de/dashboard", "dashboard", [["addMeetup", []]], {"selectedMeetupId": m}),
                   _livewire("add-again", "stranger", "/de/dashboard", "dashboard", [["addMeetup", []]],
                             {"selectedMeetupId": m}),
                   _livewire("remove", "stranger", "/de/dashboard", "dashboard", [["removeMeetup", [m]]])],
         "tables": ["meetup_user"], "expect": {"broadcasts": 0, "webhooks": 0}},
        # mount() presets country_id from the route's country (de); the same-page steps carry the snapshot on, so
        # each step sets every property it relies on.
        # OLD 593480a: the coordinates come only from the OpenStreetMap pick (osmPlace.osm_id required, the
        # number fields are gone); a name typed before the pick is kept.
        {"id": "cities:livewire-create", "domain": "cities", "covers": ["livewire:cities.create::createCity"],
         "steps": [_livewire("missing-name", "stranger", "/de/city-create", "cities.create", [["createCity", []]],
                             {"name": ""}, status=422),
                   _livewire("no-place", "stranger", "/de/city-create", "cities.create", [["createCity", []]],
                             {"name": "Parity Ohneort", "latitude": 49.7, "longitude": 8.4}, status=422),
                   _livewire("zero-coordinates", "stranger", "/de/city-create", "cities.create", [["createCity", []]],
                             {"name": "Parity Nullpunkt",
                              "osmPlace": {**OSM_PLACE, "osm_id": 987654320, "osm_lat": 0, "osm_lon": 0}}, status=422),
                   _livewire("create", "stranger", "/de/city-create", "cities.create", [["createCity", []]],
                             {"name": " Parity Livewirestadt ", "osmPlace": OSM_PLACE})],
         "tables": ["cities"], "expect": {"inserted": {"cities": 1}, "broadcasts": "min:1", "webhooks": 0}},
        # The meetup forms' "Stadt hinzufügen" flyout (OLD 593480a): an OpenStreetMap search (lib/sinks.py NominatimStub)
        # and a pick from its hits; the city is created at once and the meetup form stays open. The same place
        # again (osm_type/osm_id) selects that city; a name the country already has waits for confirmDuplicateCity.
        # The search fills the locked newCityResults, so search and pick go in one request.
        {"id": "cities:meetup-form-choose-city", "domain": "cities",
         "covers": ["livewire:meetups.create::chooseCity", "livewire:meetups.edit::chooseCity"],
         "steps": [_ctx(ctx["country"], ctx["city_name"], ctx["meetup"]),
                   _livewire("search-too-short", "stranger", "/de/meetup-create", "meetups.create", [["searchCity", []]],
                             {"newCityCountryId": ctx["country"], "newCityQuery": "Pa"}, status=422),
                   _livewire("create-form", "stranger", "/de/meetup-create", "meetups.create",
                             [["searchCity", []], ["chooseCity", [0]]],
                             {"newCityCountryId": ctx["country"], "newCityQuery": "Parity Osmstadt"}),
                   _livewire("create-form-no-such-hit", "stranger", "/de/meetup-create", "meetups.create",
                             [["searchCity", []], ["chooseCity", [4]]],
                             {"newCityCountryId": ctx["country"], "newCityQuery": "Parity Osmdorf"}),
                   _livewire("edit-form-same-place", "owner", f"/de/meetup-edit/{m}", "meetups.edit",
                             [["searchCity", []], ["chooseCity", [0]]],
                             {"newCityCountryId": ctx["country"], "newCityQuery": "Parity Osmstadt"}),
                   _livewire("edit-form-same-name", "owner", f"/de/meetup-edit/{m}", "meetups.edit",
                             [["searchCity", []], ["chooseCity", [0]]],
                             {"newCityCountryId": ctx["country"], "newCityQuery": ctx["city_name"]}),
                   _livewire("edit-form-same-name-confirmed", "owner", f"/de/meetup-edit/{m}", "meetups.edit",
                             [["chooseCity", [0]]], {"confirmDuplicateCity": True})],
         "tables": ["cities"], "expect": {"inserted": {"cities": 2}, "broadcasts": "min:2", "webhooks": 0}},
        # createLecturer goes on to the new lecturer's edit page; the unique rule sees the untrimmed name.
        {"id": "lecturers:livewire-create", "domain": "lecturers", "covers": ["livewire:lecturers.create::createLecturer"],
         "steps": [_livewire("missing-name", "stranger", "/de/lecturer-create", "lecturers.create",
                             [["createLecturer", []]], {"name": "", "website": "https://example.org/dozent"}, status=422),
                   _livewire("create", "stranger", "/de/lecturer-create", "lecturers.create", [["createLecturer", []]],
                             {"name": " Parity Livewire Dozent ", "subtitle": "Harness ", "website": "https://example.org/dozent"}),
                   _livewire("duplicate", "stranger", "/de/lecturer-create", "lecturers.create", [["createLecturer", []]],
                             {"name": "Parity Livewire Dozent", "website": "https://example.org/dozent"}, status=422)],
         "tables": ["lecturers"], "expect": {"inserted": {"lecturers": 1}, "broadcasts": "min:1", "webhooks": 0}},
        # updateLecturer stays on the page; only the creator (or a super admin) reaches it.
        {"id": "lecturers:livewire-edit", "domain": "lecturers", "covers": ["livewire:lecturers.edit::updateLecturer"],
         "steps": [_step("store", "POST", "/api/lecturers", {"name": "Parity Edit Dozent", "subtitle": "Harness",
                                                             "active": True}, auth="stranger", status=201),
                   _livewire("edit-forbidden", "owner", "/de/lecturer-edit/{step:store:data.id}", "lecturers.edit",
                             [["updateLecturer", []]], {"intro": "x"}, status=403),
                   _livewire("invalid-website", "stranger", "/de/lecturer-edit/{step:store:data.id}", "lecturers.edit",
                             [["updateLecturer", []]], {"website": "kein link"}, status=422),
                   _livewire("edit", "stranger", "/de/lecturer-edit/{step:store:data.id}", "lecturers.edit",
                             [["updateLecturer", []]], {"website": None, "intro": " Neu vom Harness. "})],
         "tables": ["lecturers"], "expect": {"inserted": {"lecturers": 1}, "broadcasts": "min:2", "webhooks": 0}},
        # The city comes from the API so the edit page has a known id; everyone may enrich it, only its creator
        # (stranger) may change the five identity fields.
        {"id": "cities:livewire-edit", "domain": "cities", "covers": ["livewire:cities.edit::updateCity"],
         "steps": [_step("store", "POST", "/api/cities",
                         {"country_id": ctx["country"], "name": "Parity Editstadt", "longitude": 8.4, "latitude": 49.6},
                         auth="stranger", status=201),
                   _livewire("enrich", "owner", "/de/city-edit/{step:store:data.id}", "cities.edit",
                             [["updateCity", []]], {"latitude": 49.65}),
                   # OLD 593480a: a picked place sets the coordinates, whatever the latitude/longitude say.
                   _livewire("enrich-osm", "owner", "/de/city-edit/{step:store:data.id}", "cities.edit",
                             [["updateCity", []]], {"osmPlace": {**OSM_PLACE, "osm_name": "Parity Editstadt",
                                                                 "osm_lat": 49.66, "osm_lon": 8.41}}),
                   _livewire("identity-forbidden", "owner", "/de/city-edit/{step:store:data.id}", "cities.edit",
                             [["updateCity", []]], {"name": "Fremdstadt"}, status=403),
                   _livewire("rename", "stranger", "/de/city-edit/{step:store:data.id}", "cities.edit",
                             [["updateCity", []]], {"name": "Parity Editstadt am Rhein", "population": 1200})],
         "tables": ["cities"], "expect": {"inserted": {"cities": 1}, "broadcasts": "min:3", "webhooks": 0}},
        {"id": "settings:api-tokens", "domain": "settings",
         "covers": ["livewire:settings.api-tokens::createToken", "livewire:settings.api-tokens::deleteToken"],
         "steps": [_livewire("create-invalid", "owner", "/de/settings/api-tokens", "settings.api-tokens",
                             [["createToken", []]], {"name": ""}, status=422),
                   _livewire("create", "owner", "/de/settings/api-tokens", "settings.api-tokens", [["createToken", []]],
                             {"name": "parity-livewire-token"}),
                   # another user's token: deleteToken scopes to the session user's tokens, nothing happens
                   _livewire("delete-foreign", "owner", "/de/settings/api-tokens", "settings.api-tokens",
                             [["deleteToken", [ctx["first_token_id"] + 1]]]),
                   _livewire("delete-own", "owner", "/de/settings/api-tokens", "settings.api-tokens",
                             [["deleteToken", [ctx["first_token_id"]]]])],
         "tables": [], "expect": {"inserted": {"personal_access_tokens": 1}, "broadcasts": 0, "webhooks": 0}},
        # The event landing page's RSVP buttons as a signed-in user (id_<id>|name). The name has no padding:
        # Livewire keeps `string $name` as typed, NEW trims it like every form request (reported deviation).
        {"id": "meetup-events:landingpage-rsvp", "domain": "meetup-events",
         "covers": ["livewire:meetups.landingpage-event::attend", "livewire:meetups.landingpage-event::mightAttend",
                    "livewire:meetups.landingpage-event::cannotCome"],
         "steps": [_livewire("too-short", "stranger", rsvp_page, "meetups.landingpage-event", [["mightAttend", []]],
                             {"name": "x"}, status=422),
                   _livewire("attend", "stranger", rsvp_page, "meetups.landingpage-event", [["attend", []]],
                             {"name": "Parity Gast"}),
                   _livewire("maybe", "stranger", rsvp_page, "meetups.landingpage-event", [["mightAttend", []]],
                             {"name": "Parity Gast"}),
                   _livewire("attend-again", "stranger", rsvp_page, "meetups.landingpage-event", [["attend", []]],
                             {"name": "Parity Gast Zwei"}),
                   _livewire("cannot-come", "stranger", rsvp_page, "meetups.landingpage-event", [["cannotCome", []]])],
         # OLD 593480a (D12a) stamps every portal answer in meetup_event_rsvp_times, one row per (event, user).
         "tables": ["meetup_events", "meetups", "meetup_event_rsvp_times"],
         "expect": {"inserted": {"meetup_event_rsvp_times": 1}, "broadcasts": "min:1", "webhooks": "min:1"}},
        {"id": "tags:picker-create", "domain": "tags", "covers": ["livewire:tags.picker::createTag"],
         "steps": [_livewire("too-short", "owner", f"/de/meetup/{m}/events/create", "tags.picker", [["createTag", ["x"]]]),
                   _livewire("create", "owner", f"/de/meetup/{m}/events/create", "tags.picker",
                             [["createTag", ["Parity Harness Tag"]]]),
                   _livewire("create-again", "owner", f"/de/meetup/{m}/events/create", "tags.picker",
                             [["createTag", ["parity harness tag"]]])],
         "tables": ["tags"], "expect": {"inserted": {"tags": 1}, "broadcasts": "min:0", "webhooks": "min:0"}},
    ]
    if ctx.get("service") is not None:
        edit = f"/de/service-edit/{ctx['service']}"
        out.append(
            {"id": "services:livewire-edit-delete", "domain": "services",
             "covers": ["livewire:services.edit::save", "livewire:App\\Livewire\\Forms\\ServiceForm::update",
                        "livewire:services.landingpage::delete"],
             "steps": [_livewire("edit-forbidden", "stranger", edit, "services.edit", [["save", []]], status=403),
                       _livewire("edit", "service_owner", edit, "services.edit", [["save", []]],
                                 {"form.intro": "Updated by the parity harness."}),
                       _livewire("delete-forbidden", "stranger", f"/de/service/{ctx['service_slug']}",
                                 "services.landingpage", [["delete", []]], status=403),
                       _livewire("delete", "service_owner", f"/de/service/{ctx['service_slug']}", "services.landingpage",
                                 [["delete", []]])],
             "tables": ["self_hosted_services", "taggables"], "expect": {"broadcasts": "min:0", "webhooks": "min:0"}})
    if ctx.get("board_npub"):
        hook = "/api/webhook-subscriptions"
        board = f"UPDATE users SET nostr = '{ctx['board_npub']}' WHERE id = {ctx['board']};"
        out.append(
            {"id": "admin:webhooks", "domain": "admin",
             "covers": ["livewire:admin.webhooks::approve", "livewire:admin.webhooks::reject", "livewire:admin.webhooks::revoke"],
             "steps": [_step("store-a", "POST", hook, {"url": "https://203.0.113.10:8443/parity-a", "resources": ["meetup"]},
                             auth="stranger", status=201, random_keys=["secret"]),
                       _step("store-b", "POST", hook, {"url": "https://203.0.113.10:8443/parity-b", "resources": ["meetup"]},
                             auth="stranger", status=201, random_keys=["secret"]),
                       _livewire("not-board", "owner", "/de/admin/webhooks", "admin.webhooks",
                                 [["approve", ["{step:store-a:data.id}"]]], status=403),
                       _login("board-login", "nostr", "board"),
                       _semantic("grant-board", "sql", sql=board),
                       _livewire("approve", "board", "/de/admin/webhooks", "admin.webhooks",
                                 [["approve", ["{step:store-a:data.id}"]]]),
                       _livewire("reject", "board", "/de/admin/webhooks", "admin.webhooks",
                                 [["reject", ["{step:store-b:data.id}"]]]),
                       _livewire("revoke", "board", "/de/admin/webhooks", "admin.webhooks",
                                 [["revoke", ["{step:store-a:data.id}"]]])],
             "tables": ["users"], "expect": {"inserted": {"webhook_subscriptions": 2}, "broadcasts": "min:0",
                                             "webhooks": "min:0"}})
    return out


def upload_scenarios(ctx):
    """Media uploads (Spatie): media rows, files on the side's own public disk (originals by sha256,
    conversions within the image tolerance), the resource response with the media URLs."""
    m = ctx["meetup"]
    return [
        {"id": "meetups:logo", "domain": "meetups", "covers": ["route:POST api/meetup/{meetup}/logo"],
         "steps": [_step("upload", "POST", f"/api/meetup/{m}/logo", files={"file": "logo.png"}),
                   _step("upload-forbidden", "POST", f"/api/meetup/{m}/logo", auth="stranger", status=403,
                         files={"file": "logo.png"}),
                   _step("upload-invalid", "POST", f"/api/meetup/{m}/logo", status=422)],
         "tables": ["meetups"], "expect": {"files": "min:2", "broadcasts": "min:0", "webhooks": "min:0"}},
        {"id": "courses:logo", "domain": "courses",
         "covers": ["route:POST api/courses", "route:POST api/courses/{course}/logo"],
         "steps": [_step("store", "POST", "/api/courses",
                         {"name": "Parity Logo Course", "lecturer_id": ctx["lecturer"], "description": "A course."},
                         auth="stranger", status=201),
                   _step("upload", "POST", "/api/courses/{step:store:data.id}/logo", auth="stranger",
                         files={"file": "logo.png"}),
                   _step("upload-forbidden", "POST", "/api/courses/{step:store:data.id}/logo", auth="revoker",
                         status=403, files={"file": "logo.png"})],
         "tables": ["courses"], "expect": {"inserted": {"courses": 1, "media": 1}, "files": "min:2"}},
        {"id": "lecturers:avatar", "domain": "lecturers",
         "covers": ["route:POST api/lecturers", "route:POST api/lecturers/{lecturer}/avatar"],
         "steps": [_step("store", "POST", "/api/lecturers", {"name": "Parity Avatar Lecturer", "subtitle": "Harness"},
                         auth="stranger", status=201),
                   _step("upload", "POST", "/api/lecturers/{step:store:data.id}/avatar", auth="stranger",
                         files={"file": "avatar.jpg"}),
                   _step("upload-forbidden", "POST", "/api/lecturers/{step:store:data.id}/avatar", auth="revoker",
                         status=403, files={"file": "avatar.jpg"})],
         "tables": ["lecturers"], "expect": {"inserted": {"lecturers": 1, "media": 1}, "files": "min:2"}},
    ]


def leader_scenarios(ctx):
    """Leader delegation by npub (meetup_user.is_leader). The candidate is a fixture user with a test npub."""
    m = ctx["meetup"]
    leaders = f"/api/meetup/{m}/leaders"
    return [
        {"id": "meetups:leaders", "domain": "meetups",
         "covers": ["route:POST api/meetup/{meetup}/leaders", "route:DELETE api/meetup/{meetup}/leaders/{user}"],
         "steps": [_step("appoint", "POST", leaders, {"npub": test_npub("candidate")}, status=201),
                   _step("appoint-again", "POST", leaders, {"npub": test_npub("candidate")}, status=201),
                   _step("appoint-forbidden", "POST", leaders, {"npub": test_npub("stranger")}, auth="stranger", status=403),
                   _step("appoint-invalid", "POST", leaders, {"npub": "npub1notanpub"}, status=422),
                   _step("revoke-creator", "DELETE", f"{leaders}/{ctx['owner']}", status=403),
                   _step("revoke", "DELETE", f"{leaders}/{ctx['candidate']}")],
         "tables": ["meetup_user"], "expect": {"broadcasts": "min:0", "webhooks": "min:0"}},
        # A npub without an account: OLD creates the user (random 10-character name, email from the npub).
        # The new user's name (and the avatar URL built from it) is random by design.
        {"id": "meetups:leaders-new-account", "domain": "meetups", "covers": ["route:POST api/meetup/{meetup}/leaders"],
         "steps": [_step("appoint", "POST", leaders, {"npub": test_npub(FRESH_NOSTR_LABEL)}, status=201,
                         random_keys=["name", "avatar"])],
         "tables": ["meetup_user", "users", "blind_indexes"],
         "expect": {"inserted": {"users": 1}, "broadcasts": "min:0", "webhooks": "min:0"}},
    ]


def scenarios(ctx):
    """All write scenarios. The meetup-events ones are the reference set (mutation probe: the first)."""
    m, e = ctx["meetup"], ctx["event"]
    event_body = {"meetup_id": m, "start": JSON_FUTURE_START, "end": JSON_FUTURE_END, "title": "Parity write test",
                  "location": "Parity Hall", "description": "Created by the parity harness.",
                  "link": "https://example.org/parity"}
    store = "route:POST api/meetup-events"
    out = [
        {"id": "meetup-events:store", "domain": "meetup-events", "covers": [store],
         "steps": [_step("store", "POST", "/api/meetup-events", event_body, status=201)],
         "tables": ["meetup_events", "meetups"],
         "expect": {"inserted": {"meetup_events": 1}, "broadcasts": "min:1", "webhooks": "min:1"}},
        {"id": "meetup-events:store-invalid", "domain": "meetup-events", "covers": [store],
         "steps": [_step("store", "POST", "/api/meetup-events", {k: v for k, v in event_body.items() if k != "start"},
                         status=422),
                   _step("store-too-long-link", "POST", "/api/meetup-events", {**event_body, "link": TOO_LONG_URL},
                         status=422)],
         "tables": [], "expect": {"untouched": ["meetup_events", "api_changes"], "broadcasts": 0, "webhooks": 0}},
        {"id": "meetup-events:store-forbidden", "domain": "meetup-events", "covers": [store],
         "steps": [_step("store", "POST", "/api/meetup-events", event_body, auth="stranger", status=403)],
         "tables": [], "expect": {"untouched": ["meetup_events", "api_changes"], "broadcasts": 0, "webhooks": 0}},
        {"id": "meetup-events:store-unauthenticated", "domain": "meetup-events", "covers": [store],
         "steps": [_step("store", "POST", "/api/meetup-events", event_body, auth=None, status=401)],
         "tables": [], "expect": {"untouched": ["meetup_events", "api_changes", "personal_access_tokens"],
                                  "broadcasts": 0, "webhooks": 0}},
        {"id": "meetup-events:store-series", "domain": "meetup-events", "covers": [store],
         "steps": [_step("store", "POST", "/api/meetup-events",
                         {**event_body, "link": LONG_URL, "recurrence_type": "weekly", "recurrence_interval": 1,
                          "recurrence_end_date": "2030-06-04"}, status=201, random_keys=["recurrence_group"])],
         # Three, not four: OLD CreateMeetupEventSeries passes Carbon::parse('2030-06-04') (midnight) as the
         # series end, so the 19:00 occurrence on June 4 lies after it. Measured on OLD 2026-12-02.
         "tables": ["meetup_events", "meetups"],
         "expect": {"inserted": {"meetup_events": 3}, "broadcasts": "min:3", "webhooks": "min:3"}},
        {"id": "meetup-events:update", "domain": "meetup-events", "covers": ["route:PATCH api/meetup-events/{meetupEvent}"],
         "steps": [_step("update", "PATCH", f"/api/meetup-events/{e}",
                         {"title": "Parity renamed", "description": "Updated by the parity harness.",
                          "links": [{"url": "https://example.org/a", "label": "A"}, {"url": "https://example.org/b"}]}),
                   _step("update-long-links", "PATCH", f"/api/meetup-events/{e}",
                         {"links": [{"url": LONG_URL, "label": "Lang"}, {"url": "https://example.org/b"}]}),
                   _step("update-too-long-link", "PATCH", f"/api/meetup-events/{e}", {"links": [{"url": TOO_LONG_URL}]},
                         status=422)],
         "tables": ["meetup_events", "meetups"], "expect": {"broadcasts": "min:1", "webhooks": "min:1"}},
        {"id": "meetup-events:update-forbidden", "domain": "meetup-events",
         "covers": ["route:PATCH api/meetup-events/{meetupEvent}"],
         "steps": [_step("update", "PATCH", f"/api/meetup-events/{e}", {"title": "Hijacked"}, auth="stranger", status=403)],
         "tables": [], "expect": {"untouched": ["meetup_events", "api_changes"], "broadcasts": 0, "webhooks": 0}},
        {"id": "meetup-events:rsvp", "domain": "meetup-events",
         "covers": ["route:POST api/meetup-events/{meetupEvent}/rsvp"],
         "steps": [_step("attend", "POST", f"/api/meetup-events/{e}/rsvp", {"status": "attending"}, auth="stranger"),
                   _step("attend-again", "POST", f"/api/meetup-events/{e}/rsvp", {"status": "attending"}, auth="stranger"),
                   _step("maybe", "POST", f"/api/meetup-events/{e}/rsvp", {"status": "maybe"}, auth="stranger"),
                   _step("bogus", "POST", f"/api/meetup-events/{e}/rsvp", {"status": "perhaps"}, auth="stranger", status=422),
                   _step("none", "POST", f"/api/meetup-events/{e}/rsvp", {"status": "none"}, auth="stranger"),
                   _step("owner-attends", "POST", f"/api/meetup-events/{e}/rsvp", {"status": "attending"})],
         # OLD 593480a (D12a) stamps every portal answer in meetup_event_rsvp_times, one row per (event, user).
         "tables": ["meetup_events", "meetups", "meetup_event_rsvp_times"],
         "expect": {"inserted": {"meetup_event_rsvp_times": 2}, "broadcasts": "min:1", "webhooks": "min:1"}},
        {"id": "meetups:store-update", "domain": "meetups",
         "covers": ["route:POST api/meetup", "route:PATCH api/meetup/{meetup}"],
         "steps": [_step("store", "POST", "/api/meetup",
                         {"name": "Parity Write Meetup", "city_id": ctx["city"], "intro": "Parity intro.",
                          "webpage": "https://example.org/parity-meetup", "telegram_link": LONG_URL, "signal": LONG_SIGNAL,
                          "rsvp_enabled": True}, auth="stranger", status=201),
                   _step("update", "PATCH", "/api/meetup/{step:store:data.id}",
                         {"intro": "Parity intro, updated.", "attendees_public": False}, auth="stranger"),
                   _step("update-forbidden", "PATCH", "/api/meetup/{step:store:data.id}", {"intro": "x"}, auth="revoker",
                         status=403),
                   _step("update-long-url", "PATCH", "/api/meetup/{step:store:data.id}", {"webpage": LONG_URL},
                         auth="stranger"),
                   _step("update-too-long-url", "PATCH", "/api/meetup/{step:store:data.id}", {"webpage": TOO_LONG_URL},
                         auth="stranger", status=422)],
         # OLD MeetupController@store adds the creator to "my meetups" (meetup_user pivot).
         "tables": ["meetups", "meetup_user"],
         "expect": {"inserted": {"meetups": 1}, "broadcasts": "min:2", "webhooks": "min:2"}},
        {"id": "meetups:my-meetups", "domain": "meetups",
         "covers": ["route:POST api/my-meetups/{meetup:slug}", "route:DELETE api/my-meetups/{meetup:slug}"],
         "steps": [_step("add", "POST", f"/api/my-meetups/{ctx['meetup_slug']}", auth="stranger", status=201),
                   _step("add-again", "POST", f"/api/my-meetups/{ctx['meetup_slug']}", auth="stranger"),
                   _step("remove", "DELETE", f"/api/my-meetups/{ctx['meetup_slug']}", auth="stranger"),
                   _step("remove-again", "DELETE", f"/api/my-meetups/{ctx['meetup_slug']}", auth="stranger")],
         "tables": ["meetup_user"], "expect": {}},
        # The DB state is compared at the end of a scenario: a chain that undoes itself (add, remove) leaves
        # nothing to compare there, so the write half also runs on its own.
        {"id": "meetups:my-meetups-add", "domain": "meetups", "covers": ["route:POST api/my-meetups/{meetup:slug}"],
         "steps": [_step("add", "POST", f"/api/my-meetups/{ctx['meetup_slug']}", auth="stranger", status=201)],
         "tables": ["meetup_user"], "expect": {"inserted": {"meetup_user": 1}, "broadcasts": 0, "webhooks": 0}},
        # OLD 593480a (issue #167): a slug a meetup gave up keeps answering. A GET under it redirects 301 to the same
        # path under the current slug (query kept), any other method resolves to the meetup directly. The sql step
        # puts the meetup_slug_redirects row a rename leaves behind (meetups:livewire-edit-slug renames through
        # the form), so NEW is compared on the redirect without implementing the rename form. The event page's
        # Volt component declares only $event, so OLD never binds {meetup:slug} there and answers 200 under any slug.
        {"id": "meetups:retired-slug", "domain": "meetups", "covers": ["route:POST api/my-meetups/{meetup:slug}"],
         "steps": [_semantic("retire", "sql",
                             sql=f"insert into meetup_slug_redirects (meetup_id, slug, created_at, updated_at) values "
                                 f"({m}, '{RETIRED_SLUG}', '{FIXTURE_TIMESTAMP}', '{FIXTURE_TIMESTAMP}')"),
                   _visit("landing", "stranger", f"/de/meetup/{RETIRED_SLUG}", status=301),
                   _visit("landing-query", "stranger", f"/de/meetup/{RETIRED_SLUG}?ref=parity", status=301),
                   _visit("event", "stranger", f"/de/meetup/{RETIRED_SLUG}/event/{e}", status=200),
                   _visit("unknown", "stranger", "/de/meetup/parity-no-such-slug", status=404),
                   _step("add", "POST", f"/api/my-meetups/{RETIRED_SLUG}", auth="stranger", status=201),
                   _semantic("retire-btc-map", "sql",
                             sql=f"insert into meetup_slug_redirects (meetup_id, slug, created_at, updated_at) values "
                                 f"({BTC_MAP_MEETUP}, '{BTC_MAP_SLUG}', '{FIXTURE_TIMESTAMP}', '{FIXTURE_TIMESTAMP}')"),
                   _step("btc-map", "GET", "/api/btc-map-communities", auth=None)],
         "tables": ["meetup_user", "meetup_slug_redirects"],
         "expect": {"inserted": {"meetup_user": 1}, "broadcasts": 0, "webhooks": 0}},
        {"id": "cities:store-update", "domain": "cities",
         "covers": ["route:POST api/cities", "route:PATCH api/cities/{city}"],
         "steps": [_step("store", "POST", "/api/cities",
                         {"country_id": ctx["country"], "name": "Parityhausen", "longitude": 8.5, "latitude": 49.75},
                         auth="stranger", status=201),
                   _step("update", "PATCH", "/api/cities/{step:store:data.id}",
                         {"name": "Parityhausen am See", "population": 1234}, auth="stranger"),
                   _step("update-identity-forbidden", "PATCH", "/api/cities/{step:store:data.id}", {"name": "Fremd"},
                         auth="revoker", status=403)],
         "tables": ["cities"], "expect": {"inserted": {"cities": 1}, "broadcasts": "min:2", "webhooks": 0}},
        {"id": "lecturers:store-update", "domain": "lecturers",
         "covers": ["route:POST api/lecturers", "route:PATCH api/lecturers/{lecturer}"],
         "steps": [_step("store", "POST", "/api/lecturers",
                         {"name": "Parity Lecturer", "subtitle": "Harness", "website": "https://example.org/lecturer"},
                         auth="stranger", status=201),
                   _step("update", "PATCH", "/api/lecturers/{step:store:data.id}", {"intro": "Updated intro."},
                         auth="stranger"),
                   _step("update-forbidden", "PATCH", "/api/lecturers/{step:store:data.id}", {"intro": "x"},
                         auth="revoker", status=403),
                   _step("update-long-website", "PATCH", "/api/lecturers/{step:store:data.id}", {"website": LONG_URL},
                         auth="stranger"),
                   _step("update-too-long-website", "PATCH", "/api/lecturers/{step:store:data.id}",
                         {"website": TOO_LONG_URL}, auth="stranger", status=422)],
         "tables": ["lecturers"], "expect": {"inserted": {"lecturers": 1}, "broadcasts": "min:2", "webhooks": 0}},
        {"id": "courses:store-update", "domain": "courses",
         "covers": ["route:POST api/courses", "route:PATCH api/courses/{course}"],
         "steps": [_step("store", "POST", "/api/courses",
                         {"name": "Parity Course", "lecturer_id": ctx["lecturer"], "description": "A course."},
                         auth="stranger", status=201),
                   _step("update", "PATCH", "/api/courses/{step:store:data.id}", {"description": "Updated."},
                         auth="stranger"),
                   _step("update-forbidden", "PATCH", "/api/courses/{step:store:data.id}", {"description": "x"},
                         auth="revoker", status=403)],
         "tables": ["courses"], "expect": {"inserted": {"courses": 1}, "broadcasts": "min:2", "webhooks": 0}},
        # createCourse goes on to the new course's edit page; SetsCreatedBy fills created_by.
        {"id": "courses:livewire-create", "domain": "courses", "covers": ["livewire:courses.create::createCourse"],
         "steps": [_livewire("missing-lecturer", "stranger", "/de/course-create", "courses.create", [["createCourse", []]],
                             {"name": "Parity Livewire Kurs"}, status=422),
                   _livewire("unknown-lecturer", "stranger", "/de/course-create", "courses.create", [["createCourse", []]],
                             {"name": "Parity Livewire Kurs", "lecturer_id": 999999}, status=422),
                   _livewire("create", "stranger", "/de/course-create", "courses.create", [["createCourse", []]],
                             {"name": " Parity Livewire Kurs ", "lecturer_id": ctx["lecturer"],
                              "description": " Grundlagen. "})],
         "tables": ["courses"], "expect": {"inserted": {"courses": 1}, "broadcasts": "min:1", "webhooks": 0}},
        # updateCourse stays on the page; only the creator (or a super admin) reaches it.
        {"id": "courses:livewire-edit", "domain": "courses", "covers": ["livewire:courses.edit::updateCourse"],
         "steps": [_step("store", "POST", "/api/courses", {"name": "Parity Edit Kurs", "lecturer_id": ctx["lecturer"]},
                         auth="stranger", status=201),
                   _livewire("edit-forbidden", "owner", "/de/course-edit/{step:store:data.id}", "courses.edit",
                             [["updateCourse", []]], {"description": "x"}, status=403),
                   _livewire("missing-name", "stranger", "/de/course-edit/{step:store:data.id}", "courses.edit",
                             [["updateCourse", []]], {"name": ""}, status=422),
                   _livewire("edit", "stranger", "/de/course-edit/{step:store:data.id}", "courses.edit",
                             [["updateCourse", []]], {"name": "Parity Edit Kurs", "description": " Neu. "})],
         "tables": ["courses"], "expect": {"inserted": {"courses": 1}, "broadcasts": "min:2", "webhooks": 0}},
        # The ctx course belongs to a non-fixture user; the sql step hands it to the stranger on every side, so
        # the stranger stores dates onto its own course.
        {"id": "course-events:store-update", "domain": "course-events",
         "covers": ["route:POST api/course-events", "route:PATCH api/course-events/{courseEvent}"],
         "steps": [_semantic("own-course", "sql",
                             sql=f"update courses set created_by = {ctx['stranger']} where id = {ctx['course']}"),
                   _step("store", "POST", "/api/course-events",
                         {"course_id": ctx["course"], "city_id": ctx["city"], "location": "Parity Hall",
                          "from": JSON_FUTURE_START, "to": JSON_FUTURE_END, "link": "https://example.org/course-event"},
                         auth="stranger", status=201),
                   _step("update", "PATCH", "/api/course-events/{step:store:data.id}", {"location": "Parity Annex"},
                         auth="stranger"),
                   _step("update-forbidden", "PATCH", "/api/course-events/{step:store:data.id}", {"location": "x"},
                         auth="revoker", status=403),
                   _step("update-long-link", "PATCH", "/api/course-events/{step:store:data.id}", {"link": LONG_URL},
                         auth="stranger"),
                   _step("update-too-long-link", "PATCH", "/api/course-events/{step:store:data.id}",
                         {"link": TOO_LONG_URL}, auth="stranger", status=422)],
         "tables": ["course_events", "courses"],
         "expect": {"inserted": {"course_events": 1}, "broadcasts": "min:2", "webhooks": 0}},
        # OLD's StoreCourseEventRequest authorizes only `create`, so any token adds dates to any course. NEW asks
        # createForCourse, as the Livewire form does, and answers 403: a deliberate deviation (accepted.json).
        {"id": "course-events:store-foreign-course", "domain": "course-events",
         "covers": ["route:POST api/course-events"],
         "steps": [_step("store-foreign-course", "POST", "/api/course-events",
                         {"course_id": ctx["course"], "city_id": ctx["city"], "location": "Parity Hall",
                          "from": JSON_FUTURE_START, "to": JSON_FUTURE_END, "link": "https://example.org/course-event"},
                         auth="stranger", status=201)],
         "tables": ["course_events"],
         "expect": {"inserted": {"course_events": 1}, "broadcasts": "min:1", "webhooks": 0}},
        # OLD 593480a (053bd0c): the course date form adds a missing city from an OpenStreetMap search. Only
        # place/boundary hits are offered (the stub's highway row is dropped, so index 1 is no hit), useCity
        # creates the city with its OSM reference, and the same name again selects the city it created.
        {"id": "course-events:livewire-add-city", "domain": "course-events",
         "covers": ["livewire:courses.create-edit-events::useCity"],
         "steps": [_ctx(ctx["country"], ctx["course"]),
                   _semantic("own-course", "sql",
                             sql=f"update courses set created_by = {ctx['stranger']} where id = {ctx['course']}"),
                   _livewire("search-too-short", "stranger", f"/de/course/{ctx['course']}/events/create",
                             "courses.create-edit-events", [["searchCity", []]],
                             {"newCityCountryId": ctx["country"], "newCityQuery": "P"}, status=422),
                   _livewire("use-filtered-hit", "stranger", f"/de/course/{ctx['course']}/events/create",
                             "courses.create-edit-events", [["searchCity", []], ["useCity", [1]]],
                             {"newCityCountryId": ctx["country"], "newCityQuery": "Parity Kursstadt"}),
                   _livewire("use", "stranger", f"/de/course/{ctx['course']}/events/create",
                             "courses.create-edit-events", [["searchCity", []], ["useCity", [0]]],
                             {"newCityCountryId": ctx["country"], "newCityQuery": "Parity Kursstadt"}),
                   _livewire("use-again", "stranger", f"/de/course/{ctx['course']}/events/create",
                             "courses.create-edit-events", [["searchCity", []], ["useCity", [0]]],
                             {"newCityCountryId": ctx["country"], "newCityQuery": "parity kursstadt"})],
         "tables": ["cities", "courses"], "expect": {"inserted": {"cities": 1}, "broadcasts": "min:1", "webhooks": 0}},
        # save() on the create page asks createForCourse, on the edit page update on the date; both redirect to
        # the course's landing page.
        {"id": "course-events:livewire-save", "domain": "course-events",
         "covers": ["livewire:courses.create-edit-events::save"],
         "steps": [_semantic("own-course", "sql",
                             sql=f"update courses set created_by = {ctx['stranger']} where id = {ctx['course']}"),
                   _step("store", "POST", "/api/course-events",
                         {"course_id": ctx["course"], "city_id": ctx["city"], "location": "Parity Hall",
                          "from": JSON_FUTURE_START, "to": JSON_FUTURE_END, "link": "https://example.org/course-event"},
                         auth="stranger", status=201),
                   _livewire("create-forbidden", "owner", f"/de/course/{ctx['course']}/events/create",
                             "courses.create-edit-events", [["save", []]], {**COURSE_EVENT_FORM, "city_id": ctx["city"]},
                             status=403),
                   _livewire("missing-link", "stranger", f"/de/course/{ctx['course']}/events/create",
                             "courses.create-edit-events", [["save", []]],
                             {**COURSE_EVENT_FORM, "city_id": ctx["city"], "link": ""}, status=422),
                   _livewire("create", "stranger", f"/de/course/{ctx['course']}/events/create",
                             "courses.create-edit-events", [["save", []]], {**COURSE_EVENT_FORM, "city_id": ctx["city"]}),
                   _livewire("edit", "stranger", f"/de/course/{ctx['course']}/events/{{step:store:data.id}}/edit",
                             "courses.create-edit-events", [["save", []]],
                             {**COURSE_EVENT_FORM, "city_id": ctx["city"], "location": " Parity Annex ", "toTime": "22:00"})],
         "tables": ["course_events", "courses", "taggables"],
         "expect": {"inserted": {"course_events": 2}, "broadcasts": "min:3", "webhooks": 0}},
        {"id": "course-events:livewire-delete", "domain": "course-events",
         "covers": ["livewire:courses.create-edit-events::delete"],
         "steps": [_semantic("own-course", "sql",
                             sql=f"update courses set created_by = {ctx['stranger']} where id = {ctx['course']}"),
                   _step("store", "POST", "/api/course-events",
                         {"course_id": ctx["course"], "city_id": ctx["city"], "location": "Parity Hall",
                          "from": JSON_FUTURE_START, "to": JSON_FUTURE_END, "link": "https://example.org/course-event"},
                         auth="stranger", status=201),
                   _livewire("delete-forbidden", "owner", f"/de/course/{ctx['course']}/events/{{step:store:data.id}}/edit",
                             "courses.create-edit-events", [["delete", []]], status=403),
                   _livewire("delete", "stranger", f"/de/course/{ctx['course']}/events/{{step:store:data.id}}/edit",
                             "courses.create-edit-events", [["delete", []]])],
         "tables": ["course_events", "courses", "taggables"],
         "expect": {"inserted": {"course_events": 0}, "broadcasts": "min:2", "webhooks": 0}},
        {"id": "settings:user-name", "domain": "settings", "covers": ["route:PATCH api/user"],
         "steps": [_step("update", "PATCH", "/api/user", {"name": "Parity Renamed"}, auth="stranger"),
                   _step("invalid", "PATCH", "/api/user", {"name": ""}, auth="stranger", status=422)],
         "tables": ["users", "blind_indexes"], "expect": {"broadcasts": 0, "webhooks": 0}},
        {"id": "webhooks:subscription-lifecycle", "domain": "webhooks",
         "covers": ["route:POST api/webhook-subscriptions", "route:PATCH api/webhook-subscriptions/{webhookSubscription}",
                    "route:DELETE api/webhook-subscriptions/{webhookSubscription}"],
         "steps": [_step("store", "POST", "/api/webhook-subscriptions",
                         {"url": "https://203.0.113.10:8443/parity-new", "resources": ["meetup-event"]},
                         auth="stranger", status=201, random_keys=["secret"]),
                   _step("store-private", "POST", "/api/webhook-subscriptions",
                         {"url": "https://127.0.0.1/hook", "resources": ["meetup-event"]}, auth="stranger", status=422),
                   _step("update", "PATCH", "/api/webhook-subscriptions/{step:store:data.id}",
                         {"resources": ["meetup", "meetup-event"], "active": False}, auth="stranger"),
                   _step("update-forbidden", "PATCH", "/api/webhook-subscriptions/{step:store:data.id}",
                         {"active": True}, auth="revoker", status=403),
                   _step("delete", "DELETE", "/api/webhook-subscriptions/{step:store:data.id}", auth="stranger",
                         status=204)],
         "tables": [], "expect": {"broadcasts": 0, "webhooks": 0}},
        {"id": "webhooks:subscription-create", "domain": "webhooks", "covers": ["route:POST api/webhook-subscriptions"],
         "steps": [_step("store", "POST", "/api/webhook-subscriptions",
                         {"url": "https://203.0.113.10:8443/parity-new", "resources": ["meetup", "meetup-event"]},
                         auth="stranger", status=201, random_keys=["secret"])],
         "tables": [], "expect": {"inserted": {"webhook_subscriptions": 1}, "broadcasts": 0, "webhooks": 0}},
        {"id": "auth:mobile-token-revoke", "domain": "auth", "covers": ["route:DELETE api/mobile/token"],
         "steps": [_step("revoke", "DELETE", "/api/mobile/token", auth="revoker"),
                   _step("revoked", "DELETE", "/api/mobile/token", auth="revoker", status=401)],
         "tables": [], "expect": {"broadcasts": 0, "webhooks": 0}},
    ]
    if ctx["closed_event"] is not None:
        out.append({"id": "meetup-events:rsvp-disabled", "domain": "meetup-events",
                    "covers": ["route:POST api/meetup-events/{meetupEvent}/rsvp"],
                    "steps": [_step("attend", "POST", f"/api/meetup-events/{ctx['closed_event']}/rsvp",
                                    {"status": "attending"}, auth="stranger", status=422)],
                    "tables": [], "expect": {"untouched": ["meetup_events", "api_changes"], "broadcasts": 0, "webhooks": 0}})
    out += upload_scenarios(ctx) + leader_scenarios(ctx) + login_scenarios(ctx) + livewire_scenarios(ctx)
    out += mcp_scenarios.scenarios(ctx)
    from . import flow_scenarios  # it builds on the helpers above

    out += flow_scenarios.scenarios(ctx)
    return out


def covers(scenario_list):
    return [(s["id"], key) for s in scenario_list for key in s["covers"]]


def step_requests(scenario):
    """(method, concrete path) of every HTTP step; a reference to an earlier response stands in as id 1. Semantic
    steps (login, livewire) have no route of their own; write-new-mapping.json decides whether NEW can run them.
    A browser step sends its own request to both apps, so it needs its route (unless it is marked `fallback`: it
    expects no route to answer); a signed event in its path stands in as "%7B%7D".
    An "oauth-old-token" step sends its token requests to NEW as they are, so it needs those two routes."""
    requests = []
    for step in scenario["steps"]:
        if step.get("kind") == "oauth-old-token":
            requests += [("POST", "/mcp"), ("POST", "/oauth/token")]
        elif not step.get("kind") or (step["kind"] == "browser" and step.get("path") and not step.get("fallback")):
            path = re.sub(r"\{step:[^}]+\}", "1", step["path"]).replace("{nostr-event}", "%7B%7D")
            requests.append((step["method"], path.split("?", 1)[0]))
    return requests
