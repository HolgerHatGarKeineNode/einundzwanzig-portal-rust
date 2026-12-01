"""Route-inventory gate (test-strategy section 1.3).

Every OLD route in the parity scope must be covered by at least one corpus
request or listed in exclusions.json with a reason. The gate also fails on
stale exclusions (route gone), on routes that are both covered and excluded,
and when the inventory itself is implausibly small (floor in the same check,
so an enumerator that sees nothing cannot pass).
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


def route_key(route) -> str:
    return f"{route['method']} {route['uri']}"


def in_scope(uri: str) -> bool:
    return any(re.search(p, uri) for p in SCOPE)


def is_public_get(route) -> bool:
    if not route["uri"].startswith("api/") or "GET" not in route["method"].split("|"):
        return False
    middleware = " ".join(route.get("middleware") or [])
    return "Authenticate" not in middleware and "VereinGateToken" not in middleware


def gate(routes, corpus, exclusions):
    scoped = {route_key(r): r for r in routes if in_scope(r["uri"])}
    covered = {req["route"] for req in corpus}
    excluded = {}
    problems = []
    for entry in exclusions:
        key, reason = entry.get("route"), (entry.get("reason") or "").strip()
        if not key or len(reason) < 10:
            problems.append(f"exclusion without route or real reason: {entry}")
            continue
        if key in excluded:
            problems.append(f"duplicate exclusion: {key}")
        excluded[key] = reason
    unknown_corpus = sorted(covered - set(scoped))
    uncovered = sorted(set(scoped) - covered - set(excluded))
    stale = sorted(set(excluded) - set(scoped))
    both = sorted(covered & set(excluded))
    api_routes = [k for k, r in scoped.items() if r["uri"].startswith("api/")]
    public_get = sorted(k for k, r in scoped.items() if is_public_get(r))
    if len(api_routes) < API_ROUTE_FLOOR:
        problems.append(f"api route floor: {len(api_routes)} < {API_ROUTE_FLOOR}")
    problems += [f"uncovered and not excluded: {k}" for k in uncovered]
    problems += [f"stale exclusion (route not in OLD inventory): {k}" for k in stale]
    problems += [f"covered AND excluded: {k}" for k in both]
    problems += [f"corpus route not in scoped inventory: {k}" for k in unknown_corpus]
    summary = {
        "in_scope": len(scoped),
        "covered": len(set(scoped) & covered),
        "excluded": len(set(scoped) & set(excluded)),
        "api_routes": len(api_routes),
        "public_get_routes": len(public_get),
        "public_get_covered": len([k for k in public_get if k in covered]),
        "uncovered": len(uncovered),
        "stale_exclusions": len(stale),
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
