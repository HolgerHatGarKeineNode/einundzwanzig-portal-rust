"""Unit tests for the route-inventory gate."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import inventory  # noqa: E402


def route(method, uri, middleware=()):
    return {"method": method, "uri": uri, "middleware": list(middleware)}


API = [route("GET|HEAD", f"api/r{i}") for i in range(inventory.API_ROUTE_FLOOR)]
REASON = "write route, covered by write parity later"


def gate(routes, covered, exclusions):
    corpus = [{"route": key} for key in covered]
    return inventory.gate(routes, corpus, exclusions)


class Gate(unittest.TestCase):
    def all_covered(self):
        return [inventory.route_key(r) for r in API]

    def test_full_coverage_passes(self):
        summary, problems, public = gate(API, self.all_covered(), [])
        self.assertEqual(problems, [])
        self.assertEqual(summary["public_get_routes"], inventory.API_ROUTE_FLOOR)

    def test_uncovered_route_fails(self):
        _, problems, _ = gate(API, self.all_covered()[1:], [])
        self.assertEqual(problems, ["uncovered and not excluded: GET|HEAD api/r0"])

    def test_excluded_route_with_reason_passes_and_without_reason_fails(self):
        self.assertEqual(gate(API, self.all_covered()[1:], [{"route": "GET|HEAD api/r0", "reason": REASON}])[1], [])
        self.assertTrue(gate(API, self.all_covered()[1:], [{"route": "GET|HEAD api/r0", "reason": ""}])[1])

    def test_stale_and_contradictory_exclusions_fail(self):
        _, problems, _ = gate(API, self.all_covered(), [{"route": "GET|HEAD api/gone", "reason": REASON},
                                                        {"route": "GET|HEAD api/r1", "reason": REASON}])
        self.assertIn("stale exclusion (route not in OLD inventory): GET|HEAD api/gone", problems)
        self.assertIn("covered AND excluded: GET|HEAD api/r1", problems)

    def test_floor_fails_an_empty_inventory(self):
        _, problems, _ = gate([], [], [])
        self.assertEqual(problems, [f"api route floor: 0 < {inventory.API_ROUTE_FLOOR}"])

    def test_out_of_scope_routes_are_ignored_and_auth_routes_are_not_public(self):
        routes = API + [route("GET|HEAD", "{country:code}/meetups"), route("GET|HEAD", "api/user", ["Illuminate\\Auth\\Middleware\\Authenticate:sanctum"])]
        summary, problems, _ = gate(routes, self.all_covered() + ["GET|HEAD api/user"], [])
        self.assertEqual(problems, [])
        self.assertEqual(summary["public_get_routes"], inventory.API_ROUTE_FLOOR)


class Scramble(unittest.TestCase):
    ROUTES = [route("GET|HEAD", "api/cities"), route("POST", "api/my-meetups/{meetup:slug}"), route("GET|HEAD", "api/hidden")]

    def test_documented_subset_passes(self):
        doc = {"paths": {"/cities": {"get": {}}, "/my-meetups/{meetup}": {"post": {}}}}
        summary, problems = inventory.scramble_check(self.ROUTES, doc)
        self.assertEqual(problems, [])
        self.assertEqual(summary["undocumented_routes"], 1)

    def test_documented_operation_missing_from_route_list_fails(self):
        _, problems = inventory.scramble_check(self.ROUTES, {"paths": {"/cities": {"get": {}, "delete": {}}}})
        self.assertEqual(problems, ["documented in /docs/api.json but not in route:list: DELETE /api/cities"])


if __name__ == "__main__":
    unittest.main()
