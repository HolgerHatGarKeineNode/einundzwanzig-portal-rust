"""Write-inventory gate (P5): every write route of the app under test is classified.

- Routes: the app's `route:list --json` (live; the candidate's, the reference's in the calibration modes). A
  route is a write route when its method list holds POST, PUT, PATCH or DELETE. GET routes that write (login
  callbacks) cannot be detected from the route list; write-inventory.json names them under `get_writes`, and
  the gate checks that each still exists. Keys match canonically (lib/inventory.py route_canon), so the
  inventory keeps the spelling it was written with ({meetupEvent} where the app says {meetup_event}).
- Livewire actions and traits: frozen. They were enumerated from the PHP portal's source while it was the
  reference (every public method of every component, 146 actions in 97 entries, 3 traits; remeasured
  2026-12-04 against its prod master 593480a). The scenarios still name them as the operations they cover,
  and write-new-mapping.json translates each into the app's request. The gate checks that the frozen
  section keeps exactly that size, so an edit to it is a deliberate one.

The gate fails on: an unclassified write route, an inventory route the app no longer has (stale) or that is
no write route there, an entry without a domain or reason, a duplicate, a scenario that covers a key the
inventory does not hold as an in-scope write, a frozen section of another size, and a write route count
below the floor (in the same check, so an enumerator that sees nothing cannot pass).
"""

from __future__ import annotations

import json

from .inventory import route_canon

WRITE_METHODS = {"POST", "PUT", "PATCH", "DELETE"}
KINDS = {"write", "read", "ui"}
# Measured 2026-12-06 on the route:list of c7d48cc (the reference pinned for B1).
WRITE_ROUTE_FLOOR = 92
LIVEWIRE_FROZEN_ACTIONS = 146
LIVEWIRE_FROZEN_TRAITS = 3


def route_key(route) -> str:
    return f"{'|'.join(route['methods'])} {route['uri'].strip('/') or '/'}"


def is_write_route(route) -> bool:
    return bool(WRITE_METHODS & set(route["methods"]))


def load(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def _reasoned(entry) -> bool:
    text = entry.get("operation") if entry.get("kind", "write") == "write" and entry.get("scope", "in") == "in" else entry.get("reason")
    return bool(entry.get("domain")) and isinstance(text, str) and len(text.strip()) >= 10


def gate(routes, inventory, scenario_covers=()):
    """Returns (summary, problems, keys) with keys = {inventory key: entry} of the in-scope write operations.

    routes: the app's route:list; inventory: write-inventory.json;
    scenario_covers: [(scenario id, inventory key)] from the scenario definitions."""
    problems = []
    domains = set(inventory.get("domains", []))
    entries = {}

    def add(key, entry):
        if key in entries:
            problems.append(f"duplicate inventory entry: {key}")
        if not _reasoned(entry):
            problems.append(f"entry without domain or real operation/reason: {key}")
        if entry.get("domain") and entry["domain"] not in domains:
            problems.append(f"entry with unknown domain {entry['domain']!r}: {key}")
        entries[key] = entry

    for entry in inventory.get("routes", []):
        add(f"route:{entry['route']}", entry)
    for entry in inventory.get("get_writes", []):
        add(f"route:{entry['route']}", {**entry, "kind": "write"})
    actions = 0
    for entry in inventory.get("livewire", []):
        kind = entry.get("kind")
        if kind not in KINDS:
            problems.append(f"livewire entry with unknown kind {kind!r}: {entry.get('component')}")
        for method in entry.get("methods", []):
            add(f"livewire:{entry['component']}::{method}", entry)
            actions += 1
    for entry in inventory.get("traits", []):
        add(f"trait:{entry['trait']}", {**entry, "kind": entry.get("kind", "ui")})
    if actions != LIVEWIRE_FROZEN_ACTIONS:
        problems.append(f"frozen livewire section changed: {actions} actions, frozen at {LIVEWIRE_FROZEN_ACTIONS}")
    if len(inventory.get("traits", [])) != LIVEWIRE_FROZEN_TRAITS:
        problems.append(f"frozen trait section changed: {len(inventory.get('traits', []))} traits, "
                        f"frozen at {LIVEWIRE_FROZEN_TRAITS}")

    by_canon = {route_canon(route_key(r)): r for r in routes}
    write_routes = sorted(route_key(r) for r in routes if is_write_route(r))
    classified = {route_canon(k.removeprefix("route:")) for k in entries if k.startswith("route:")}
    for key in write_routes:
        if route_canon(key) not in classified:
            problems.append(f"unclassified write route: {key}")
    for entry in inventory.get("routes", []):
        route = by_canon.get(route_canon(entry["route"]))
        if route is None:
            problems.append(f"stale inventory route (not in route:list): {entry['route']}")
        elif not is_write_route(route):
            problems.append(f"inventory route is not a write route: {entry['route']}")
    for entry in inventory.get("get_writes", []):
        if route_canon(entry["route"]) not in by_canon:
            problems.append(f"stale get_writes route (not in route:list): {entry['route']}")
    if len(write_routes) < WRITE_ROUTE_FLOOR:
        problems.append(f"write route floor: {len(write_routes)} < {WRITE_ROUTE_FLOOR}")

    operations = {k: e for k, e in entries.items()
                  if (k.startswith("route:") or k.startswith("livewire:"))
                  and e.get("kind", "write") == "write" and e.get("scope", "in") == "in"}
    covered = {}
    for scenario_id, key in scenario_covers:
        if key not in operations:
            problems.append(f"scenario {scenario_id} covers {key}, which is no in-scope write operation of the inventory")
        covered.setdefault(key, []).append(scenario_id)

    per_domain = {}
    for key, entry in operations.items():
        d = per_domain.setdefault(entry["domain"], {"operations": 0, "http": 0, "livewire": 0, "with_scenarios": 0})
        d["operations"] += 1
        d["livewire" if key.startswith("livewire:") else "http"] += 1
        d["with_scenarios"] += 1 if key in covered else 0
    summary = {
        "write_routes": len(write_routes),
        "get_write_routes": len(inventory.get("get_writes", [])),
        "livewire_actions": actions,
        "livewire_write_actions": sum(1 for k in operations if k.startswith("livewire:")),
        "out_of_scope": sum(1 for e in entries.values() if e.get("scope") == "out"),
        "in_scope_write_operations": len(operations),
        "operations_with_scenarios": len(covered.keys() & operations.keys()),
        "per_domain": dict(sorted(per_domain.items())),
    }
    return summary, problems, operations
