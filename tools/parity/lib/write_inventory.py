"""Write-inventory gate (P5): every OLD write route and every Livewire action is classified.

Two enumerations, both read from OLD itself, never from a list kept by hand:

- Routes: OLD `route:list --json` (live). A route is a write route when its method list holds
  POST, PUT, PATCH or DELETE. GET routes that write (login callbacks) cannot be detected from
  the route list; write-inventory.json names them under `get_writes`, and the gate checks that
  each still exists.
- Livewire actions: every `public function` of every component, read from OLD's source
  (resources/views/livewire/**/*.blade.php single-file components and app/Livewire/**/*.php
  classes), plus the traits the components use. In Livewire every public method is callable from
  the browser, so every one of them is either a write, a read helper or UI state, and the
  inventory has to say which.

Lifecycle hooks and computed-property accessors are classified by name (LIFECYCLE, COMPUTED),
not by an entry: Livewire refuses to call them from the browser
(DirectlyCallingLifecycleHooksNotAllowedException), so they are no action. `updated*` and
`updating*` property hooks are NOT in that set: they run on a property change sent from the
browser and can write (timezone/chooser::updatedSelectedTimezone updates the user).

The gate fails on: an unclassified route or action, an inventory entry that no longer exists in
OLD (stale), an entry without a domain or reason, a duplicate, a scenario that covers a key the
inventory does not hold as an in-scope write, and counts below the floors (in the same check, so
an extractor that sees nothing cannot pass).
"""

from __future__ import annotations

import json
import os
import re

WRITE_METHODS = {"POST", "PUT", "PATCH", "DELETE"}
KINDS = {"write", "read", "ui"}
# Livewire refuses to call these from the browser (lifecycle hooks), or they are view-data hooks of
# single-file components (with, placeholder, rules, messages) that the framework calls itself.
LIFECYCLE = {"mount", "boot", "booted", "hydrate", "dehydrate", "render", "rendering", "rendered", "updating",
             "updated", "exception", "placeholder", "with", "rules", "messages", "validationAttributes"}
# mountSeoTrait(), bootWithPagination(): trait lifecycle hooks; getFooProperty(): computed accessor.
TRAIT_LIFECYCLE = re.compile(r"^(mount|boot|booted|hydrate|dehydrate|updating|updated|rendering|rendered)[A-Z]\w*Trait$")
COMPUTED = re.compile(r"^get[A-Z]\w*Property$")
PUBLIC_FUNCTION = re.compile(r"\bpublic\s+(?:static\s+)?function\s+&?\s*([A-Za-z_]\w*)\s*\(")
# Trait `use` statements sit inside the class body; namespace imports above it carry a backslash or sit before it.
CLASS_START = re.compile(r"\bclass\b[^;{]*\{")
TRAIT_USE = re.compile(r"^\s*use\s+([A-Z]\w*(?:\s*,\s*[A-Z]\w*)*)\s*;", re.M)
# Measured 2026-12-02 against OLD (einundzwanzig-portal): 52 write routes in route:list (APP_ENV=production),
# 235 public Livewire methods in 55 components, 141 of them no lifecycle hook or computed accessor.
# Remeasured 2026-12-04 against OLD prod master 593480a: 52 write routes, 146 actions.
WRITE_ROUTE_FLOOR = 52
LIVEWIRE_ACTION_FLOOR = 146


# Livewire 4 registers its endpoints under a hashed prefix (`livewire-7e6ffd6c/update`); the hash is not
# part of the contract, so the inventory names the route `livewire-{hash}/update`.
LIVEWIRE_PREFIX = re.compile(r"^livewire-[0-9a-f]+/")


def route_key(route) -> str:
    return f"{route['method']} {LIVEWIRE_PREFIX.sub('livewire-{hash}/', route['uri'])}"


def is_write_route(route) -> bool:
    return bool(WRITE_METHODS & set(route["method"].split("|")))


def component_name(rel_path: str) -> str:
    """'resources/views/livewire/meetups/landingpage-event.blade.php' -> 'meetups.landingpage-event';
    'app/Livewire/Forms/ServiceForm.php' -> 'App\\Livewire\\Forms\\ServiceForm'."""
    rel = rel_path.replace(os.sep, "/")
    if rel.startswith("resources/views/livewire/"):
        return rel[len("resources/views/livewire/"):].removesuffix(".blade.php").replace("/", ".")
    return "App\\" + rel.removeprefix("app/").removesuffix(".php").replace("/", "\\")


def php_section(text: str, rel_path: str) -> str:
    """The PHP part of a single-file component (up to the first `?>`); a class file as is."""
    if rel_path.endswith(".blade.php"):
        end = text.find("?>")
        return text[:end] if end >= 0 else text
    return text


def is_auto_classified(method: str) -> bool:
    return method in LIFECYCLE or COMPUTED.match(method) is not None or TRAIT_LIFECYCLE.match(method) is not None


def extract_livewire(old_root):
    """{component: {"methods": [public methods], "traits": [used traits], "file": rel path}} from OLD's source."""
    found = {}
    for base in ("resources/views/livewire", "app/Livewire"):
        top = os.path.join(old_root, base)
        for dirpath, _dirs, files in os.walk(top):
            for name in sorted(files):
                if not (name.endswith(".blade.php") or (base == "app/Livewire" and name.endswith(".php"))):
                    continue
                path = os.path.join(dirpath, name)
                rel = os.path.relpath(path, old_root)
                with open(path, encoding="utf-8") as fh:
                    php = php_section(fh.read(), rel)
                methods = PUBLIC_FUNCTION.findall(php)
                body = CLASS_START.search(php)
                body_text = php[body.end():] if body else ""
                traits = sorted({t.strip() for m in TRAIT_USE.findall(body_text) for t in m.split(",")})
                if methods or traits:
                    found[component_name(rel)] = {"methods": methods, "traits": traits, "file": rel}
    return found


def load(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def _reasoned(entry) -> bool:
    text = entry.get("operation") if entry.get("kind", "write") == "write" and entry.get("scope", "in") == "in" else entry.get("reason")
    return bool(entry.get("domain")) and isinstance(text, str) and len(text.strip()) >= 10


def gate(routes, livewire, inventory, scenario_covers=()):
    """Returns (summary, problems, keys) with keys = {inventory key: entry} of the in-scope write operations.

    routes: OLD route:list; livewire: extract_livewire(); inventory: write-inventory.json;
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
    for entry in inventory.get("livewire", []):
        kind = entry.get("kind")
        if kind not in KINDS:
            problems.append(f"livewire entry with unknown kind {kind!r}: {entry.get('component')}")
        for method in entry.get("methods", []):
            add(f"livewire:{entry['component']}::{method}", entry)
    for entry in inventory.get("traits", []):
        add(f"trait:{entry['trait']}", {**entry, "kind": entry.get("kind", "ui")})

    by_key = {route_key(r): r for r in routes}
    write_routes = sorted(k for k, r in by_key.items() if is_write_route(r))
    get_write_keys = [f"route:{e['route']}" for e in inventory.get("get_writes", [])]
    for key in write_routes:
        if f"route:{key}" not in entries:
            problems.append(f"unclassified write route: {key}")
    for entry in inventory.get("routes", []):
        if entry["route"] not in by_key:
            problems.append(f"stale inventory route (not in OLD route:list): {entry['route']}")
        elif not is_write_route(by_key[entry["route"]]):
            problems.append(f"inventory route is not a write route in OLD: {entry['route']}")
    for entry in inventory.get("get_writes", []):
        if entry["route"] not in by_key:
            problems.append(f"stale get_writes route (not in OLD route:list): {entry['route']}")

    actions, traits_used = [], set()
    for component, info in sorted(livewire.items()):
        traits_used.update(info["traits"])
        for method in info["methods"]:
            if is_auto_classified(method):
                continue
            key = f"livewire:{component}::{method}"
            actions.append(key)
            if key not in entries:
                problems.append(f"unclassified livewire action: {component}::{method} ({info['file']})")
    action_set = set(actions)
    for key in entries:
        if key.startswith("livewire:") and key not in action_set:
            problems.append(f"stale livewire entry (no such public method in OLD): {key.removeprefix('livewire:')}")
    for trait in sorted(traits_used):
        if f"trait:{trait}" not in entries:
            problems.append(f"unclassified trait used by a livewire component: {trait}")
    for key in entries:
        if key.startswith("trait:") and key.removeprefix("trait:") not in traits_used:
            problems.append(f"stale trait entry (no component uses it): {key.removeprefix('trait:')}")

    if len(write_routes) < WRITE_ROUTE_FLOOR:
        problems.append(f"write route floor: {len(write_routes)} < {WRITE_ROUTE_FLOOR}")
    if len(actions) < LIVEWIRE_ACTION_FLOOR:
        problems.append(f"livewire action floor: {len(actions)} < {LIVEWIRE_ACTION_FLOOR}")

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
        "get_write_routes": len(get_write_keys),
        "livewire_actions": len(actions),
        "livewire_write_actions": sum(1 for k in operations if k.startswith("livewire:")),
        "out_of_scope": sum(1 for e in entries.values() if e.get("scope") == "out"),
        "in_scope_write_operations": len(operations),
        "operations_with_scenarios": len(covered.keys() & operations.keys()),
        "per_domain": dict(sorted(per_domain.items())),
    }
    return summary, problems, operations
