"""Unit tests for the route-inventory gate."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import inventory  # noqa: E402


def route(method, uri, middleware=()):
    return {"method": method, "uri": uri, "middleware": list(middleware)}


API = [route("GET|HEAD", f"api/r{i}") for i in range(inventory.API_ROUTE_FLOOR)]
PAGES = [route("GET|HEAD", f"page/{i}") for i in range(inventory.GET_ROUTE_FLOOR - inventory.API_ROUTE_FLOOR)]
REASON = "write route, covered by write parity later"
HTML = "HTML page: redesign, compared page by page"
THROTTLE = "Illuminate\\Routing\\Middleware\\ThrottleRequests"


def gate(routes, covered, exclusions):
    corpus = [{"route": key} for key in covered]
    return inventory.gate(routes, corpus, exclusions)


class Gate(unittest.TestCase):
    ROUTES = API + PAGES

    def all_covered(self):
        return [inventory.route_key(r) for r in self.ROUTES]

    def test_full_coverage_passes(self):
        summary, problems, public = gate(self.ROUTES, self.all_covered(), [])
        self.assertEqual(problems, [])
        self.assertEqual(summary["public_get_routes"], inventory.GET_ROUTE_FLOOR)

    def test_uncovered_route_fails(self):
        _, problems, _ = gate(self.ROUTES, self.all_covered()[1:], [])
        self.assertEqual(problems, ["uncovered and not excluded: GET|HEAD api/r0"])

    def test_excluded_route_with_reason_passes_and_without_reason_fails(self):
        self.assertEqual(gate(self.ROUTES, self.all_covered()[1:], [{"route": "GET|HEAD api/r0", "reason": REASON}])[1], [])
        self.assertTrue(gate(self.ROUTES, self.all_covered()[1:], [{"route": "GET|HEAD api/r0", "reason": ""}])[1])

    def test_stale_and_contradictory_exclusions_fail(self):
        _, problems, _ = gate(self.ROUTES, self.all_covered(), [{"route": "GET|HEAD api/gone", "reason": REASON},
                                                                {"route": "GET|HEAD api/r1", "reason": REASON}])
        self.assertIn("stale exclusion (route not in OLD inventory): GET|HEAD api/gone", problems)
        self.assertIn("covered AND excluded: GET|HEAD api/r1", problems)

    def test_floor_fails_an_empty_inventory(self):
        _, problems, _ = gate([], [], [])
        self.assertEqual(problems, [f"api route floor: 0 < {inventory.API_ROUTE_FLOOR}",
                                    f"get route floor: 0 < {inventory.GET_ROUTE_FLOOR}"])

    def test_get_floor_fails_when_the_enumerator_misses_pages(self):
        fewer = API + PAGES[1:]
        _, problems, _ = gate(fewer, [inventory.route_key(r) for r in fewer], [])
        self.assertEqual(problems, [f"get route floor: {inventory.GET_ROUTE_FLOOR - 1} < {inventory.GET_ROUTE_FLOOR}"])

    def test_every_get_route_is_in_scope_and_auth_routes_are_not_public(self):
        user = route("GET|HEAD", "api/user", ["Illuminate\\Auth\\Middleware\\Authenticate:sanctum"])
        page = route("GET|HEAD", "{country:code}/meetups")
        _, problems, _ = gate(self.ROUTES + [page, user], self.all_covered() + ["GET|HEAD api/user"], [])
        self.assertEqual(problems, ["uncovered and not excluded: GET|HEAD {country:code}/meetups"])
        summary, problems, public = gate(self.ROUTES + [page, user], self.all_covered() + ["GET|HEAD api/user"],
                                         [{"route": "GET|HEAD {country:code}/meetups", "reason": HTML}])
        self.assertEqual(problems, [])
        self.assertNotIn("GET|HEAD api/user", public)
        self.assertEqual(summary["public_get_covered"], inventory.GET_ROUTE_FLOOR)

    def test_non_get_route_outside_scope_is_ignored(self):
        _, problems, _ = gate(self.ROUTES + [route("POST", "livewire/update")], self.all_covered(), [])
        self.assertEqual(problems, [])

    def test_routes_list_shares_one_reason_and_each_key_is_checked(self):
        pages = [inventory.route_key(r) for r in PAGES[:2]]
        _, problems, _ = gate(self.ROUTES, self.all_covered()[:-len(PAGES)] + [inventory.route_key(r) for r in PAGES[2:]],
                              [{"routes": pages, "reason": HTML}])
        self.assertEqual(problems, [])
        _, problems, _ = gate(self.ROUTES, self.all_covered(), [{"routes": pages + ["GET|HEAD gone"], "reason": HTML}])
        self.assertEqual(sorted(problems), ["covered AND excluded: GET|HEAD page/0", "covered AND excluded: GET|HEAD page/1",
                                            "stale exclusion (route not in OLD inventory): GET|HEAD gone"])

    def test_static_route_is_accepted_and_counted_as_public_get(self):
        static = next(iter(inventory.STATIC_ROUTES))
        summary, problems, public = gate(self.ROUTES, self.all_covered() + [static], [])
        self.assertEqual(problems, [])
        self.assertIn(static, public)
        self.assertEqual(summary["static_routes"], 1)
        _, problems, _ = gate(self.ROUTES, self.all_covered() + ["GET|HEAD vendor/other/{x}"], [])
        self.assertEqual(problems, ["corpus route not in scoped inventory: GET|HEAD vendor/other/{x}"])


class ThrottleBudget(unittest.TestCase):
    """The corpus must never trip a limiter: every covered limit must exceed the client's per-address budget."""

    def run_gate(self, middleware, per_ip=25):
        routes = API + PAGES + [route("GET|HEAD", "stream-calendar", middleware)]
        covered = [inventory.route_key(r) for r in routes]
        return inventory.gate(routes, [{"route": k} for k in covered], [], per_ip)

    def test_limits_above_the_budget_pass_and_the_minimum_is_reported(self):
        summary, problems, _ = self.run_gate([f"{THROTTLE}:calendar"])
        self.assertEqual(problems, [])
        self.assertEqual(summary["throttle_min_limit"], 60)
        self.assertEqual(self.run_gate([f"{THROTTLE}:30,1"])[0]["throttle_min_limit"], 30)
        self.assertEqual(self.run_gate([THROTTLE])[0]["throttle_min_limit"], inventory.DEFAULT_LIMIT)

    def test_limit_at_or_below_the_budget_fails(self):
        _, problems, _ = self.run_gate([f"{THROTTLE}:6,1"])
        self.assertEqual(len(problems), 1)
        self.assertIn("allows 6/min per address", problems[0])
        self.assertEqual(len(self.run_gate([f"{THROTTLE}:25,1"])[1]), 1)

    def test_unknown_named_limiter_fails(self):
        _, problems, _ = self.run_gate([f"{THROTTLE}:uploads"])
        self.assertEqual(problems, ["throttle: GET|HEAD stream-calendar: unknown named rate limiter 'uploads'"])

    def test_client_budget_is_below_every_limit_old_uses(self):
        from lib.client import REQUESTS_PER_IP
        self.assertLess(REQUESTS_PER_IP, min([inventory.DEFAULT_LIMIT, 30] + list(inventory.NAMED_LIMITS.values())))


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
