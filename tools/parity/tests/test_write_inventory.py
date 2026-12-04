"""Unit tests for the write-inventory gate: every write route and Livewire action classified, nothing stale."""

import json
import os
import sys
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)

from lib import write_inventory as wi  # noqa: E402

def _old_root():
    """The OLD checkout the harness itself compares against, so this test never judges a different OLD."""
    env = os.path.join(HERE, ".work", "parity.env")
    if os.path.isfile(env):
        with open(env) as fh:
            for line in fh:
                key, _, value = line.strip().partition("=")
                if key == "PARITY_OLD_ROOT" and value:
                    return os.path.normpath(os.path.join(HERE, "..", "..", value.strip().strip('"')))
    return os.path.normpath(os.path.join(HERE, "..", "..", "..", "einundzwanzig-portal"))


OLD_ROOT = _old_root()


def route(method, uri):
    return {"method": method, "uri": uri}


ROUTES = [route("POST", "api/things"), route("PATCH", "api/things/{thing}"), route("GET|HEAD", "api/things"),
          route("POST", "livewire-7e6ffd6c/update"), route("GET|HEAD", "api/callback")]
LIVEWIRE = {"things.edit": {"methods": ["mount", "render", "save", "updatedName", "getTitleProperty", "mountSeoTrait"],
                            "traits": ["SeoTrait"], "file": "resources/views/livewire/things/edit.blade.php"}}
INVENTORY = {
    "domains": ["things", "infra"],
    "routes": [{"route": "POST api/things", "domain": "things", "operation": "create a thing"},
               {"route": "PATCH api/things/{thing}", "domain": "things", "operation": "update a thing"},
               {"route": "POST livewire-{hash}/update", "domain": "infra", "scope": "out",
                "reason": "transport endpoint of the Livewire actions"}],
    "get_writes": [{"route": "GET|HEAD api/callback", "domain": "things", "operation": "callback that stores a key"}],
    "livewire": [{"component": "things.edit", "methods": ["save"], "kind": "write", "domain": "things",
                  "operation": "save a thing from the form"},
                 {"component": "things.edit", "methods": ["updatedName"], "kind": "ui", "domain": "things",
                  "reason": "form state only, persisted by save"}],
    "traits": [{"trait": "SeoTrait", "domain": "infra", "reason": "lifecycle hook only, no write"}],
}


def gate(routes=ROUTES, livewire=LIVEWIRE, inventory=INVENTORY, covers=()):
    with mock.patch.object(wi, "WRITE_ROUTE_FLOOR", 3), mock.patch.object(wi, "LIVEWIRE_ACTION_FLOOR", 2):
        return wi.gate(routes, livewire, inventory, covers)


def with_(key, value):
    return {**INVENTORY, key: value}


class Gate(unittest.TestCase):
    def test_fully_classified_inventory_passes_and_counts(self):
        summary, problems, ops = gate(covers=[("things:store", "route:POST api/things")])
        self.assertEqual(problems, [])
        self.assertEqual(summary["write_routes"], 3)
        self.assertEqual(summary["livewire_actions"], 2)
        self.assertEqual(summary["in_scope_write_operations"], 4)
        self.assertEqual(summary["operations_with_scenarios"], 1)
        self.assertEqual(summary["per_domain"]["things"], {"operations": 4, "http": 3, "livewire": 1, "with_scenarios": 1})
        self.assertIn("livewire:things.edit::save", ops)

    def test_new_write_route_fails_unclassified(self):
        _, problems, _ = gate(routes=ROUTES + [route("DELETE", "api/things/{thing}")])
        self.assertIn("unclassified write route: DELETE api/things/{thing}", problems)

    def test_any_write_method_in_a_method_list_counts(self):
        _, problems, _ = gate(routes=ROUTES + [route("GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS", "x/{y}")])
        self.assertIn("unclassified write route: GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS x/{y}", problems)

    def test_get_routes_are_not_write_routes(self):
        _, problems, _ = gate(routes=ROUTES + [route("GET|HEAD", "api/other")])
        self.assertEqual(problems, [])

    def test_livewire_hash_is_not_part_of_the_key(self):
        _, problems, _ = gate(routes=[r if "livewire" not in r["uri"] else route("POST", "livewire-0badf00d/update")
                                      for r in ROUTES])
        self.assertEqual(problems, [])

    def test_stale_route_and_stale_get_write_fail(self):
        _, problems, _ = gate(routes=[r for r in ROUTES if r["uri"] not in ("api/things/{thing}", "api/callback")])
        self.assertIn("stale inventory route (not in OLD route:list): PATCH api/things/{thing}", problems)
        self.assertIn("stale get_writes route (not in OLD route:list): GET|HEAD api/callback", problems)

    def test_inventory_route_that_is_not_a_write_route_fails(self):
        inv = with_("routes", INVENTORY["routes"] + [{"route": "GET|HEAD api/things", "domain": "things",
                                                      "operation": "not really a write"}])
        _, problems, _ = gate(inventory=inv)
        self.assertIn("inventory route is not a write route in OLD: GET|HEAD api/things", problems)

    def test_new_livewire_action_fails_unclassified(self):
        lw = {"things.edit": {**LIVEWIRE["things.edit"], "methods": LIVEWIRE["things.edit"]["methods"] + ["delete"]}}
        _, problems, _ = gate(livewire=lw)
        self.assertIn("unclassified livewire action: things.edit::delete (resources/views/livewire/things/edit.blade.php)",
                      problems)

    def test_property_hooks_are_actions_lifecycle_and_computed_are_not(self):
        self.assertTrue(all(wi.is_auto_classified(m) for m in ("mount", "render", "getTitleProperty", "mountSeoTrait",
                                                               "bootWithPaginationTrait", "with", "rules")))
        self.assertFalse(any(wi.is_auto_classified(m) for m in ("updatedName", "updatingCurrentCountry", "save",
                                                                "getAuthError", "mountain")))

    def test_stale_livewire_entry_fails(self):
        lw = {"things.edit": {**LIVEWIRE["things.edit"], "methods": ["save"]}}
        _, problems, _ = gate(livewire=lw)
        self.assertIn("stale livewire entry (no such public method in OLD): things.edit::updatedName", problems)

    def test_unclassified_and_stale_traits_fail(self):
        lw = {"things.edit": {**LIVEWIRE["things.edit"], "traits": ["WithFileUploads"]}}
        _, problems, _ = gate(livewire=lw)
        self.assertIn("unclassified trait used by a livewire component: WithFileUploads", problems)
        self.assertIn("stale trait entry (no component uses it): SeoTrait", problems)

    def test_entry_without_reason_or_unknown_domain_fails(self):
        inv = with_("livewire", [{"component": "things.edit", "methods": ["save"], "kind": "write", "domain": "things",
                                  "operation": "x"},
                                 {"component": "things.edit", "methods": ["updatedName"], "kind": "ui", "domain": "nowhere",
                                  "reason": "form state only, persisted by save"}])
        _, problems, _ = gate(inventory=inv)
        self.assertIn("entry without domain or real operation/reason: livewire:things.edit::save", problems)
        self.assertIn("entry with unknown domain 'nowhere': livewire:things.edit::updatedName", problems)

    def test_duplicate_entry_and_unknown_kind_fail(self):
        inv = with_("livewire", INVENTORY["livewire"] + [{"component": "things.edit", "methods": ["save"], "kind": "maybe",
                                                          "domain": "things", "reason": "listed a second time"}])
        _, problems, _ = gate(inventory=inv)
        self.assertIn("duplicate inventory entry: livewire:things.edit::save", problems)
        self.assertIn("livewire entry with unknown kind 'maybe': things.edit", problems)

    def test_scenario_covering_an_unknown_or_out_of_scope_key_fails(self):
        _, problems, _ = gate(covers=[("a", "route:POST api/nothing"), ("b", "route:POST livewire-{hash}/update"),
                                      ("c", "livewire:things.edit::updatedName")])
        self.assertEqual(len([p for p in problems if "which is no in-scope write operation" in p]), 3)

    def test_floor_fails_in_the_same_check_when_the_extractor_sees_nothing(self):
        _, problems, _ = wi.gate([], {}, {"domains": []})
        self.assertIn(f"write route floor: 0 < {wi.WRITE_ROUTE_FLOOR}", problems)
        self.assertIn(f"livewire action floor: 0 < {wi.LIVEWIRE_ACTION_FLOOR}", problems)


class Extract(unittest.TestCase):
    def test_single_file_component_class_file_and_traits(self):
        with tempfile.TemporaryDirectory() as root:
            sfc = os.path.join(root, "resources/views/livewire/things")
            os.makedirs(sfc)
            with open(os.path.join(sfc, "edit.blade.php"), "w") as fh:
                fh.write("<?php\nuse App\\Traits\\SeoTrait;\nuse Livewire\\Component;\n\n"
                         "new class extends Component {\n    use SeoTrait, WithPagination;\n\n"
                         "    public function mount(): void {}\n    public function save() {}\n"
                         "    private function helper() {}\n    protected function other() {}\n"
                         "    public static function make() {}\n}; ?>\n<div>public function notPhp()</div>\n")
            cls = os.path.join(root, "app/Livewire/Forms")
            os.makedirs(cls)
            with open(os.path.join(cls, "ThingForm.php"), "w") as fh:
                fh.write("<?php\nnamespace App\\Livewire\\Forms;\nuse Livewire\\Form;\n"
                         "class ThingForm extends Form\n{\n    public function store() {}\n}\n")
            found = wi.extract_livewire(root)
        self.assertEqual(found["things.edit"]["methods"], ["mount", "save", "make"])
        self.assertEqual(found["things.edit"]["traits"], ["SeoTrait", "WithPagination"])
        self.assertEqual(found["App\\Livewire\\Forms\\ThingForm"], {"methods": ["store"], "traits": [],
                                                                    "file": "app/Livewire/Forms/ThingForm.php"})


@unittest.skipUnless(os.path.isdir(os.path.join(OLD_ROOT, "resources", "views", "livewire")), "OLD checkout not present")
class RealInventory(unittest.TestCase):
    """The shipped write-inventory.json against OLD's Livewire source (routes need a live route:list: run.sh)."""

    def test_every_livewire_action_and_trait_of_old_is_classified(self):
        livewire = wi.extract_livewire(OLD_ROOT)
        with open(os.path.join(HERE, "write-inventory.json")) as fh:
            inventory = json.load(fh)
        _, problems, _ = wi.gate([], livewire, inventory)
        problems = [p for p in problems if not p.startswith(("stale inventory route", "stale get_writes", "write route floor"))]
        self.assertEqual(problems, [])


if __name__ == "__main__":
    unittest.main()
