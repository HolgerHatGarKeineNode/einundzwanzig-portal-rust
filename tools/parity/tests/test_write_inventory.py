"""Unit tests for the write-inventory gate: every write route classified, nothing stale, the Livewire section frozen."""

import copy
import json
import os
import sys
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)

from lib import write_inventory as wi  # noqa: E402
from lib import write_scenarios  # noqa: E402


def route(methods, uri):
    """A route as laravel-rust's `route:list --json` reports it."""
    return {"methods": methods.split("|"), "uri": "/" + uri.lstrip("/")}


ROUTES = [route("POST", "api/things"), route("PATCH", "api/things/{thing_id}"), route("GET|HEAD", "api/things"),
          route("GET|HEAD", "api/callback")]
INVENTORY = {
    "domains": ["things", "infra"],
    "routes": [{"route": "POST api/things", "domain": "things", "operation": "create a thing"},
               {"route": "PATCH api/things/{thing}", "domain": "things", "operation": "update a thing"}],
    "get_writes": [{"route": "GET|HEAD api/callback", "domain": "things", "operation": "callback that stores a login"}],
    "livewire": [{"component": "things.edit", "methods": ["save"], "kind": "write", "domain": "things",
                  "operation": "save the thing form"}],
    "traits": [{"trait": "SeoTrait", "kind": "ui", "domain": "infra", "reason": "lifecycle hook only, writes nothing"}],
}


def gate(routes=ROUTES, inventory=INVENTORY, covers=()):
    with mock.patch.multiple(wi, WRITE_ROUTE_FLOOR=2, LIVEWIRE_FROZEN_ACTIONS=1, LIVEWIRE_FROZEN_TRAITS=1):
        return wi.gate(routes, inventory, covers)


def edited(**changes):
    inv = copy.deepcopy(INVENTORY)
    inv.update(changes)
    return inv


class Gate(unittest.TestCase):
    def test_fully_classified_inventory_passes_and_counts(self):
        summary, problems, operations = gate(covers=[("s1", "route:POST api/things")])
        self.assertEqual(problems, [])
        self.assertEqual((summary["write_routes"], summary["get_write_routes"], summary["livewire_actions"]), (2, 1, 1))
        self.assertEqual(summary["in_scope_write_operations"], 4)
        self.assertEqual(summary["operations_with_scenarios"], 1)
        self.assertEqual(summary["per_domain"]["things"], {"operations": 4, "http": 3, "livewire": 1, "with_scenarios": 1})
        self.assertIn("livewire:things.edit::save", operations)

    def test_new_write_route_fails_unclassified(self):
        _, problems, _ = gate(routes=ROUTES + [route("DELETE", "api/things/{thing}")])
        self.assertEqual(problems, ["unclassified write route: DELETE api/things/{thing}"])

    def test_any_write_method_in_a_method_list_counts(self):
        _, problems, _ = gate(routes=ROUTES + [route("GET|POST|HEAD", "_workflow/resume")])
        self.assertEqual(problems, ["unclassified write route: GET|POST|HEAD _workflow/resume"])

    def test_get_and_any_routes_are_not_write_routes(self):
        _, problems, _ = gate(routes=ROUTES + [route("GET|HEAD", "api/other"), route("ANY", "{fallback}")])
        self.assertEqual(problems, [])

    def test_keys_match_canonically(self):
        """The inventory keeps its spelling ({thing}) where the app says {thing_id}; HEAD and order do not count."""
        inv = edited(get_writes=[{**INVENTORY["get_writes"][0], "route": "HEAD|GET api/callback"}])
        self.assertEqual(gate(inventory=inv)[1], [])

    def test_stale_route_and_stale_get_write_fail(self):
        _, problems, _ = gate(routes=[ROUTES[1], route("POST", "api/other"), ROUTES[3]],
                              inventory=edited(routes=INVENTORY["routes"] + [
                                  {"route": "POST api/other", "domain": "things", "operation": "create another thing"}]))
        self.assertEqual(problems, ["stale inventory route (not in route:list): POST api/things"])
        _, problems, _ = gate(routes=ROUTES[:3])
        self.assertEqual(problems, ["stale get_writes route (not in route:list): GET|HEAD api/callback"])

    def test_inventory_route_that_is_not_a_write_route_fails(self):
        inv = edited(routes=INVENTORY["routes"] + [{"route": "GET|HEAD api/things", "domain": "things",
                                                    "operation": "list the things"}])
        self.assertEqual(gate(inventory=inv)[1], ["inventory route is not a write route: GET|HEAD api/things"])

    def test_frozen_livewire_and_trait_sections_keep_their_size(self):
        inv = edited(livewire=[{**INVENTORY["livewire"][0], "methods": ["save", "delete"]}], traits=[])
        self.assertEqual(gate(inventory=inv)[1], ["frozen livewire section changed: 2 actions, frozen at 1",
                                                  "frozen trait section changed: 0 traits, frozen at 1"])

    def test_entry_without_reason_or_unknown_domain_fails(self):
        inv = edited(routes=[{**INVENTORY["routes"][0], "operation": "x"},
                             {**INVENTORY["routes"][1], "domain": "nowhere"}])
        self.assertEqual(gate(inventory=inv)[1], ["entry without domain or real operation/reason: route:POST api/things",
                                                  "entry with unknown domain 'nowhere': route:PATCH api/things/{thing}"])
        out = edited(routes=[INVENTORY["routes"][0], {"route": "PATCH api/things/{thing}", "domain": "infra",
                                                      "scope": "out", "reason": "short"}])
        self.assertEqual(gate(inventory=out)[1],
                         ["entry without domain or real operation/reason: route:PATCH api/things/{thing}"])

    def test_duplicate_entry_and_unknown_kind_fail(self):
        inv = edited(routes=INVENTORY["routes"] + [INVENTORY["routes"][0]],
                     livewire=[{**INVENTORY["livewire"][0], "kind": "maybe"}])
        _, problems, _ = gate(inventory=inv)
        self.assertIn("duplicate inventory entry: route:POST api/things", problems)
        self.assertIn("livewire entry with unknown kind 'maybe': things.edit", problems)

    def test_scenario_covering_an_unknown_or_out_of_scope_key_fails(self):
        inv = edited(routes=[INVENTORY["routes"][0], {"route": "PATCH api/things/{thing}", "domain": "infra",
                                                      "scope": "out", "reason": "infrastructure, not the portal's"}])
        _, problems, _ = gate(inventory=inv, covers=[("s1", "route:PATCH api/things/{thing}"), ("s2", "livewire:x::y")])
        self.assertEqual(problems, [
            "scenario s1 covers route:PATCH api/things/{thing}, which is no in-scope write operation of the inventory",
            "scenario s2 covers livewire:x::y, which is no in-scope write operation of the inventory"])

    def test_floor_fails_in_the_same_check_when_the_route_list_is_empty(self):
        _, problems, _ = gate(routes=[])
        self.assertIn("write route floor: 0 < 2", problems)


class RealInventory(unittest.TestCase):
    """The shipped write-inventory.json and scenarios (the routes need a live route:list: run.sh --write-inventory)."""

    CTX = {"meetup": 2, "owner": 1, "meetup_slug": "m", "stranger": 4, "revoker": 5, "candidate": 6, "board": 7,
           "event": 3, "closed_event": None, "country": 1, "city": 1, "lecturer": 1, "course": 1, "subscription": None,
           "first_token_id": 10, "service": 1, "service_owner": 750, "service_slug": "svc", "meetup_name": "M",
           "city_name": "C", "lecturer_name": "L", "course_name": "K",
           "board_npub": "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6",
           "tag_editor_npub": "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6"}

    def test_shipped_inventory_is_consistent_against_its_own_routes(self):
        with open(os.path.join(HERE, "write-inventory.json")) as fh:
            inventory = json.load(fh)
        routes = [route(*e["route"].split(" ", 1)) for e in inventory["routes"] + inventory["get_writes"]]
        summary, problems, _ = wi.gate(routes, inventory, write_scenarios.covers(write_scenarios.scenarios(self.CTX)))
        self.assertEqual(problems, [])
        self.assertEqual(summary["write_routes"], wi.WRITE_ROUTE_FLOOR)
        self.assertEqual(summary["livewire_actions"], wi.LIVEWIRE_FROZEN_ACTIONS)


if __name__ == "__main__":
    unittest.main()
