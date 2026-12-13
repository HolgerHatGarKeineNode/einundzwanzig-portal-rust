"""Route-inventory gate (test-strategy section 1.3).

Every route of the app under test (the candidate's `route:list --json`; the reference's in the calibration
modes) in the parity scope must be covered by at least one corpus request or listed in exclusions.json with
a reason. The scope is every GET route (pages, assets and package routes included, so a new public GET route
cannot slip past unnoticed) plus the non-GET routes matched by SCOPE (API writes, MCP, OAuth). The gate also
fails on stale exclusions (route gone), on routes that are both covered and excluded, and when the inventory
itself is implausibly small (floors in the same check, so an enumerator that sees nothing cannot pass).

Corpus requests and exclusions name a route by a key "METHODS uri" ("GET|HEAD api/meetup-events/{date}").
Keys are matched canonically (route_canon): HEAD dropped, the remaining methods sorted, every path parameter
reduced to {}. The corpus keeps the names it was written with ({country:code} where the app says
{country}); a key that matches no route, or two, fails the gate.

Corpus requests may also use a STATIC_ROUTES key: files the app serves from public/ without a route (the
blade-flags SVGs, robots.txt, the bitfest deck).

Rate limits are not checked here: route:list names the throttle middleware but not its limit. The run itself
fails on any 429 (lib/report.py), and the client stays far below the smallest limit per address
(lib/client.py REQUESTS_PER_IP).
"""

from __future__ import annotations

import json
import re

SCOPE = [r"^api/", r"^mcp$", r"^\.well-known/", r"^oauth/"]
# Measured 2026-12-06 on the route:list of c7d48cc (the reference pinned for B1): 62 API routes (api/{fallback}
# included), 116 GET routes (the two fallbacks included; GET|HEAD since laravel-rust 0.3.0, ANY before).
API_ROUTE_FLOOR = 62
GET_ROUTE_FLOOR = 116

# Served from public/ by the app's static file service, not by a route (inventory 2a "Flags":
# vendor/blade-flags/country-{code}.svg, 414 SVGs that must keep being served at that path).
STATIC_ROUTES = {
    "GET|HEAD vendor/blade-flags/{flag}": "public/vendor/blade-flags/country-{code}.svg (inventory 2a Flags)",
    "GET|HEAD robots.txt": "public/robots.txt (Disallow: /bitfest/)",
    "GET|HEAD bitfest/{path}": "public/bitfest/: index.html and its content-hashed assets (linked in at deploy time)",
    "GET|HEAD img/einundzwanzig.png": "public/img/einundzwanzig.png, the logo fallback; the file wins over the "
                                      "img/{*path} route",
}
PARAM = re.compile(r"\{[^}]*\}")
# Pages that redirect a guest to the login are not public, like the token-guarded API routes.
NOT_PUBLIC = ("Authenticate", "verein_gate", "redirect_guests")
API_VERBS = ("GET", "POST", "PUT", "PATCH", "DELETE")


def route_key(route) -> str:
    return f"{'|'.join(route['methods'])} {route['uri'].strip('/') or '/'}"


def route_canon(key: str):
    """('GET', '{}/meetup/world') for 'GET|HEAD {country:code}/meetup/world' and 'GET|HEAD /{country}/meetup/world'."""
    verbs, _, uri = key.partition(" ")
    return "|".join(sorted(m for m in verbs.split("|") if m != "HEAD")), PARAM.sub("{}", uri.strip("/")) or "/"


def is_get(route) -> bool:
    return bool({"GET", "ANY"} & set(route["methods"]))


def in_scope(route) -> bool:
    return is_get(route) or any(re.search(p, route["uri"].strip("/")) for p in SCOPE)


def is_public_get(route) -> bool:
    if not is_get(route):
        return False
    middleware = " ".join(route.get("middleware") or [])
    return not any(marker in middleware for marker in NOT_PUBLIC)


def resolve(keys, by_canon):
    """({key: inventory key} for the keys that match exactly one route canonically, [problems])."""
    out, problems = {}, []
    for key in sorted(keys):
        found = by_canon.get(route_canon(key), [])
        if len(found) == 1:
            out[key] = found[0]
        elif found:
            problems.append(f"route key {key} matches several routes: {', '.join(found)}")
    return out, problems


def expand_exclusions(exclusions):
    """[(route key, reason, entry)] from entries with `route` or a `routes` list."""
    out = []
    for entry in exclusions:
        keys = entry.get("routes") if isinstance(entry.get("routes"), list) else [entry.get("route")]
        for key in keys:
            out.append((key, (entry.get("reason") or "").strip(), entry))
    return out


def gate(routes, corpus, exclusions):
    """Returns (summary, problems, public GET route keys incl. static routes), in the corpus's spelling where
    the corpus covers the route."""
    scoped = {route_key(r): r for r in routes if in_scope(r)}
    by_canon = {}
    for key in scoped:
        by_canon.setdefault(route_canon(key), []).append(key)
    excluded, problems = {}, []
    for key, reason, entry in expand_exclusions(exclusions):
        if not key or len(reason) < 10:
            problems.append(f"exclusion without route or real reason: {entry}")
            continue
        if key in excluded:
            problems.append(f"duplicate exclusion: {key}")
        excluded[key] = reason
    corpus_keys = {req["route"] for req in corpus}
    static_covered = corpus_keys & set(STATIC_ROUTES)
    covered_map, ambiguous = resolve(corpus_keys - set(STATIC_ROUTES), by_canon)
    excluded_map, ambiguous_excl = resolve(excluded, by_canon)
    problems += ambiguous + ambiguous_excl
    covered, excl = set(covered_map.values()), set(excluded_map.values())
    unknown_corpus = sorted(k for k in corpus_keys - set(STATIC_ROUTES) if route_canon(k) not in by_canon)
    uncovered = sorted(set(scoped) - covered - excl)
    stale = sorted(k for k in excluded if route_canon(k) not in by_canon)
    both = sorted(covered & excl)
    api_routes = [k for k, r in scoped.items() if r["uri"].strip("/").startswith("api/")]
    get_routes = [k for k, r in scoped.items() if is_get(r)]
    public_inventory = {k for k, r in scoped.items() if is_public_get(r)}
    public_get = sorted([k for k, v in covered_map.items() if v in public_inventory]
                        + sorted(public_inventory - covered) + sorted(static_covered))
    if len(api_routes) < API_ROUTE_FLOOR:
        problems.append(f"api route floor: {len(api_routes)} < {API_ROUTE_FLOOR}")
    if len(get_routes) < GET_ROUTE_FLOOR:
        problems.append(f"get route floor: {len(get_routes)} < {GET_ROUTE_FLOOR}")
    problems += [f"uncovered and not excluded: {k}" for k in uncovered]
    problems += [f"stale exclusion (no such route in the inventory): {k}" for k in stale]
    problems += [f"covered AND excluded: {k}" for k in both]
    problems += [f"corpus route not in scoped inventory: {k}" for k in unknown_corpus]
    summary = {
        "in_scope": len(scoped),
        "get_routes": len(get_routes),
        "covered": len(covered),
        "excluded": len(excl),
        "static_routes": len(static_covered),
        "api_routes": len(api_routes),
        "public_get_routes": len(public_get),
        "public_get_covered": len([k for k in public_get if k in corpus_keys]),
        "uncovered": len(uncovered),
        "stale_exclusions": len(stale),
    }
    return summary, problems, public_get


def load_exclusions(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh).get("exclusions", [])


def scramble_check(routes, openapi):
    """Second source (the live GET /docs/api.json of the app whose route list this is): every documented
    operation must exist in the route list. Routes missing from the document are allowed and only counted."""
    canon = lambda method, path: (method, PARAM.sub("{}", path))
    listed = {canon(m, r["uri"]) for r in routes if r["uri"].startswith("/api/") for m in r["methods"] if m in API_VERBS}
    documented = set()
    for path, ops in (openapi.get("paths") or {}).items():
        full = path if path.startswith("/api/") else "/api" + path
        documented |= {canon(m.upper(), full) for m in ops if m.upper() in API_VERBS}
    only_documented = sorted(documented - listed)
    summary = {"scramble_operations": len(documented), "route_list_api_operations": len(listed),
               "undocumented_routes": len(listed - documented), "only_in_scramble": len(only_documented)}
    return summary, [f"documented in /docs/api.json but not in route:list: {m} {p}" for m, p in only_documented]
