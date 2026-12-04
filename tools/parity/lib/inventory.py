"""Route-inventory gate (test-strategy section 1.3).

Every OLD route in the parity scope must be covered by at least one corpus
request or listed in exclusions.json with a reason. The scope is every GET route
of OLD (pages, assets and package routes included, so a new public GET route
cannot slip past unnoticed) plus the non-GET routes matched by SCOPE (API writes,
MCP, OAuth). The gate also fails on stale exclusions (route gone), on routes that
are both covered and excluded, when the inventory itself is implausibly small
(floors in the same check, so an enumerator that sees nothing cannot pass), and
when a covered route's rate limit is not above the per-address request budget of
the client (the corpus would trip the limiter, lib/client.py).

Corpus requests may also use a STATIC_ROUTES key: files OLD's web server serves
from public/ without a Laravel route (the blade-flags SVGs, robots.txt, the bitfest deck).
"""

from __future__ import annotations

import json
import re

SCOPE = [
    r"^api/",
    r"^mcp$",
    r"^\.well-known/",
    r"^oauth/",
    r"^stream-calendar$",
    r"^\{country:code\}/meetup/stream-calendar$",
    r"^img",
    r"^error/\{code\}$",
    r"^docs/api\.json$",
    # legacy redirects
    r"^/$",
    r"^\{country:code\}/(venues|settings)$",
    r"^\{country:code\}/meetup/(overview|world|meetup-events)$",
]
API_ROUTE_FLOOR = 61
# GET routes in OLD's route:list under the parity env (APP_ENV=production), measured 2026-12-02: 149 (OLD 3a32c2e).
# Remeasured 2026-12-04 against OLD prod master 593480a: 148. Four password pages left (confirm-password,
# forgot-password, reset-password/{token}, {country:code}/settings/password), three Flux phone assets came:
# 149 - 4 + 3. The floor follows the measured count down by one; lowered on purpose, decided by the console.
GET_ROUTE_FLOOR = 148

# Served from einundzwanzig-portal public/ by the web server, not by a route (inventory 2a "Flags":
# asset('vendor/blade-flags/country-{code}.svg'), 414 SVGs that must keep being served at that path).
STATIC_ROUTES = {
    "GET|HEAD vendor/blade-flags/{flag}": "public/vendor/blade-flags/country-{code}.svg (inventory 2a Flags)",
    "GET|HEAD robots.txt": "public/robots.txt (Disallow: /bitfest/ since OLD 593480a)",
    "GET|HEAD bitfest/{path}": "public/bitfest/: index.html and its content-hashed assets (new in OLD 593480a)",
    "GET|HEAD img/einundzwanzig.png": "public/img/einundzwanzig.png, the logoSquare() fallback (new in OLD 593480a); "
                                      "the file wins over the img/{path} Glide route",
}

THROTTLE = re.compile(r"ThrottleRequests(?::(.+))?$")
# Named limiters: einundzwanzig-portal app/Providers/AppServiceProvider.php
#   RateLimiter::for('calendar', ...) return Limit::perMinute(60)->by($request->ip());
#   RateLimiter::for('livewire', ...) return Limit::perMinute(120)->by($request->ip());
NAMED_LIMITS = {"calendar": 60, "livewire": 120}
# `ThrottleRequests` without arguments: Laravel's defaults handle($request, $next, $maxAttempts = 60, $decayMinutes = 1).
DEFAULT_LIMIT = 60


def route_key(route) -> str:
    return f"{route['method']} {route['uri']}"


def is_get(route) -> bool:
    return "GET" in route["method"].split("|")


def in_scope(route) -> bool:
    return is_get(route) or any(re.search(p, route["uri"]) for p in SCOPE)


def is_public_get(route) -> bool:
    if not is_get(route):
        return False
    middleware = " ".join(route.get("middleware") or [])
    return "Authenticate" not in middleware and "VereinGateToken" not in middleware


def throttle_limit(route):
    """Smallest per-minute limit of the route's throttle middleware, None if unthrottled, or a str problem."""
    limits = []
    for m in route.get("middleware") or []:
        found = THROTTLE.search(m)
        if not found:
            continue
        arg = found.group(1)
        if arg is None:
            limits.append(DEFAULT_LIMIT)
        elif arg.split(",")[0].isdigit():
            limits.append(int(arg.split(",")[0]))
        elif arg in NAMED_LIMITS:
            limits.append(NAMED_LIMITS[arg])
        else:
            return f"unknown named rate limiter {arg!r}"
    return min(limits) if limits else None


def expand_exclusions(exclusions):
    """[(route key, reason, entry)] from entries with `route` or a `routes` list."""
    out = []
    for entry in exclusions:
        keys = entry.get("routes") if isinstance(entry.get("routes"), list) else [entry.get("route")]
        for key in keys:
            out.append((key, (entry.get("reason") or "").strip(), entry))
    return out


def gate(routes, corpus, exclusions, requests_per_ip=None):
    """Returns (summary, problems, public GET route keys incl. static routes)."""
    scoped = {route_key(r): r for r in routes if in_scope(r)}
    covered = {req["route"] for req in corpus}
    excluded = {}
    problems = []
    for key, reason, entry in expand_exclusions(exclusions):
        if not key or len(reason) < 10:
            problems.append(f"exclusion without route or real reason: {entry}")
            continue
        if key in excluded:
            problems.append(f"duplicate exclusion: {key}")
        excluded[key] = reason
    static_covered = covered & set(STATIC_ROUTES)
    unknown_corpus = sorted(covered - set(scoped) - set(STATIC_ROUTES))
    uncovered = sorted(set(scoped) - covered - set(excluded))
    stale = sorted(set(excluded) - set(scoped))
    both = sorted(covered & set(excluded))
    api_routes = [k for k, r in scoped.items() if r["uri"].startswith("api/")]
    get_routes = [k for k, r in scoped.items() if is_get(r)]
    public_get = sorted([k for k, r in scoped.items() if is_public_get(r)] + sorted(static_covered))
    if len(api_routes) < API_ROUTE_FLOOR:
        problems.append(f"api route floor: {len(api_routes)} < {API_ROUTE_FLOOR}")
    if len(get_routes) < GET_ROUTE_FLOOR:
        problems.append(f"get route floor: {len(get_routes)} < {GET_ROUTE_FLOOR}")
    problems += [f"uncovered and not excluded: {k}" for k in uncovered]
    problems += [f"stale exclusion (route not in OLD inventory): {k}" for k in stale]
    problems += [f"covered AND excluded: {k}" for k in both]
    problems += [f"corpus route not in scoped inventory: {k}" for k in unknown_corpus]
    limits = []
    for key in sorted(covered & set(scoped)):
        limit = throttle_limit(scoped[key])
        if isinstance(limit, str):
            problems.append(f"throttle: {key}: {limit}")
        elif limit is not None:
            limits.append(limit)
            if requests_per_ip is not None and limit <= requests_per_ip:
                problems.append(f"throttle: {key} allows {limit}/min per address, the client sends up to "
                                f"{requests_per_ip} per address: the corpus would trip it")
    summary = {
        "in_scope": len(scoped),
        "get_routes": len(get_routes),
        "covered": len(set(scoped) & covered),
        "excluded": len(set(scoped) & set(excluded)),
        "static_routes": len(static_covered),
        "api_routes": len(api_routes),
        "public_get_routes": len(public_get),
        "public_get_covered": len([k for k in public_get if k in covered]),
        "uncovered": len(uncovered),
        "stale_exclusions": len(stale),
        "throttle_min_limit": min(limits) if limits else None,
    }
    return summary, problems, public_get


def load_exclusions(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh).get("exclusions", [])


def scramble_check(routes, openapi):
    """Second source (live GET /docs/api.json): every documented operation must
    exist in route:list. Routes missing from the document are allowed (Scramble
    skips #[ExcludeRouteFromDocs]) and only counted."""
    listed = set()
    for r in routes:
        if r["uri"].startswith("api/"):
            for method in r["method"].split("|"):
                if method != "HEAD":
                    listed.add((method, "/" + r["uri"]))
    documented = set()
    for path, ops in (openapi.get("paths") or {}).items():
        full = path if path.startswith("/api/") else "/api" + path
        for method in ops:
            if method.upper() in ("GET", "POST", "PUT", "PATCH", "DELETE"):
                documented.add((method.upper(), full))
    # route:list writes {meetup:slug}; OpenAPI writes {meetup}
    strip = lambda s: {(m, re.sub(r"\{(\w+):\w+\}", r"{\1}", p)) for m, p in s}
    only_documented = sorted(strip(documented) - strip(listed))
    summary = {"scramble_operations": len(documented), "route_list_api_operations": len(listed),
               "undocumented_routes": len(strip(listed) - strip(documented)), "only_in_scramble": len(only_documented)}
    return summary, [f"documented in /docs/api.json but not in route:list: {m} {p}" for m, p in only_documented]
