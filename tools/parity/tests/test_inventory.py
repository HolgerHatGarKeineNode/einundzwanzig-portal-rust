"""Unit tests for the route-inventory gate."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import inventory  # noqa: E402


def route(methods, uri, middleware=()):
    """A route as laravel-rust's `route:list --json` reports it."""
    return {"methods": methods.split("|"), "uri": "/" + uri.lstrip("/"), "middleware": list(middleware)}


API = [route("GET|HEAD", f"api/r{i}") for i in range(inventory.API_ROUTE_FLOOR)]
PAGES = [route("GET|HEAD", f"page/{i}") for i in range(inventory.GET_ROUTE_FLOOR - inventory.API_ROUTE_FLOOR)]
REASON = "write route, covered by write parity later"
HTML = "HTML page: not in the read corpus yet"


def gate(routes, covered, exclusions):
    corpus = [{"route": key} for key in covered]
    return inventory.gate(routes, corpus, exclusions)


class Keys(unittest.TestCase):
    def test_route_key_strips_the_leading_slash_and_keeps_the_root(self):
        self.assertEqual(inventory.route_key(route("GET|HEAD", "api/cities")), "GET|HEAD api/cities")
        self.assertEqual(inventory.route_key({"methods": ["GET", "HEAD"], "uri": "/"}), "GET|HEAD /")

    def test_canonical_form_ignores_head_order_and_parameter_names(self):
        self.assertEqual(inventory.route_canon("GET|HEAD {country:code}/meetup/world"),
                         inventory.route_canon("HEAD|GET /{country}/meetup/world"))
        self.assertEqual(inventory.route_canon("PATCH api/meetup-events/{meetupEvent}"),
                         inventory.route_canon("PATCH api/meetup-events/{meetup_event}"))
        self.assertNotEqual(inventory.route_canon("GET|HEAD api/cities"), inventory.route_canon("POST api/cities"))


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

    def test_a_new_candidate_route_fails_until_covered_or_excluded(self):
        new = route("GET|HEAD", "{country}/new-page")
        _, problems, _ = gate(self.ROUTES + [new], self.all_covered(), [])
        self.assertEqual(problems, ["uncovered and not excluded: GET|HEAD {country}/new-page"])
        _, problems, _ = gate(self.ROUTES + [new], self.all_covered() + ["GET|HEAD {country:code}/new-page"], [])
        self.assertEqual(problems, [])

    def test_excluded_route_with_reason_passes_and_without_reason_fails(self):
        self.assertEqual(gate(self.ROUTES, self.all_covered()[1:], [{"route": "GET|HEAD api/r0", "reason": REASON}])[1], [])
        self.assertTrue(gate(self.ROUTES, self.all_covered()[1:], [{"route": "GET|HEAD api/r0", "reason": ""}])[1])

    def test_stale_and_contradictory_exclusions_fail(self):
        _, problems, _ = gate(self.ROUTES, self.all_covered(), [{"route": "GET|HEAD api/gone", "reason": REASON},
                                                                {"route": "GET|HEAD api/r1", "reason": REASON}])
        self.assertIn("stale exclusion (no such route in the inventory): GET|HEAD api/gone", problems)
        self.assertIn("covered AND excluded: GET|HEAD api/r1", problems)

    def test_floor_fails_an_empty_inventory(self):
        _, problems, _ = gate([], [], [])
        self.assertEqual(problems, [f"api route floor: 0 < {inventory.API_ROUTE_FLOOR}",
                                    f"get route floor: 0 < {inventory.GET_ROUTE_FLOOR}"])

    def test_get_floor_fails_when_the_enumerator_misses_pages(self):
        fewer = API + PAGES[1:]
        _, problems, _ = gate(fewer, [inventory.route_key(r) for r in fewer], [])
        self.assertEqual(problems, [f"get route floor: {inventory.GET_ROUTE_FLOOR - 1} < {inventory.GET_ROUTE_FLOOR}"])

    def test_every_get_route_is_in_scope_and_guarded_routes_are_not_public(self):
        user = route("GET|HEAD", "api/user", ["laravel::auth::middleware::Authenticate"])
        settings = route("GET|HEAD", "{country}/settings/profile", ["app::http::middleware::redirect_guests"])
        page = route("GET|HEAD", "{country}/meetups")
        covered = self.all_covered() + ["GET|HEAD api/user"]
        _, problems, _ = gate(self.ROUTES + [page, user, settings], covered,
                              [{"route": "GET|HEAD {country}/settings/profile", "reason": HTML}])
        self.assertEqual(problems, ["uncovered and not excluded: GET|HEAD {country}/meetups"])
        summary, problems, public = gate(self.ROUTES + [page, user, settings], covered,
                                         [{"route": "GET|HEAD {country:code}/meetups", "reason": HTML},
                                          {"route": "GET|HEAD {country}/settings/profile", "reason": HTML}])
        self.assertEqual(problems, [])
        self.assertNotIn("GET|HEAD api/user", public)
        self.assertNotIn("GET|HEAD {country}/settings/profile", public)
        self.assertEqual(summary["public_get_covered"], inventory.GET_ROUTE_FLOOR)

    def test_any_routes_are_get_routes(self):
        fallback = route("ANY", "{fallback}")
        _, problems, _ = gate(self.ROUTES + [fallback], self.all_covered(), [])
        self.assertEqual(problems, ["uncovered and not excluded: ANY {fallback}"])

    def test_non_get_route_outside_scope_is_ignored(self):
        _, problems, _ = gate(self.ROUTES + [route("POST", "{country}/meetups")], self.all_covered(), [])
        self.assertEqual(problems, [])

    def test_non_get_api_route_is_in_scope(self):
        _, problems, _ = gate(self.ROUTES + [route("POST", "api/meetup")], self.all_covered(), [])
        self.assertEqual(problems, ["uncovered and not excluded: POST api/meetup"])

    def test_a_key_matching_two_routes_fails(self):
        twins = [route("GET|HEAD", "x/{a}"), route("GET|HEAD", "x/{b}")]
        _, problems, _ = gate(self.ROUTES + twins, self.all_covered() + ["GET|HEAD x/{id}"], [])
        self.assertIn("route key GET|HEAD x/{id} matches several routes: GET|HEAD x/{a}, GET|HEAD x/{b}", problems)

    def test_routes_list_shares_one_reason_and_each_key_is_checked(self):
        pages = [inventory.route_key(r) for r in PAGES[:2]]
        _, problems, _ = gate(self.ROUTES, self.all_covered()[:-len(PAGES)] + [inventory.route_key(r) for r in PAGES[2:]],
                              [{"routes": pages, "reason": HTML}])
        self.assertEqual(problems, [])
        _, problems, _ = gate(self.ROUTES, self.all_covered(), [{"routes": pages + ["GET|HEAD gone"], "reason": HTML}])
        self.assertEqual(sorted(problems), ["covered AND excluded: GET|HEAD page/0", "covered AND excluded: GET|HEAD page/1",
                                            "stale exclusion (no such route in the inventory): GET|HEAD gone"])

    def test_static_route_is_accepted_and_counted_as_public_get(self):
        static = next(iter(inventory.STATIC_ROUTES))
        summary, problems, public = gate(self.ROUTES, self.all_covered() + [static], [])
        self.assertEqual(problems, [])
        self.assertIn(static, public)
        self.assertEqual(summary["static_routes"], 1)
        _, problems, _ = gate(self.ROUTES, self.all_covered() + ["GET|HEAD vendor/other/{x}"], [])
        self.assertEqual(problems, ["corpus route not in scoped inventory: GET|HEAD vendor/other/{x}"])

    def test_shipped_exclusions_load_and_each_has_a_reason(self):
        entries = inventory.load_exclusions(os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                                                         "exclusions.json"))
        self.assertTrue(entries)
        self.assertEqual([k for k, reason, _ in inventory.expand_exclusions(entries) if len(reason) < 10], [])


class Scramble(unittest.TestCase):
    ROUTES = [route("GET|HEAD", "api/cities"), route("POST", "api/my-meetups/{meetup}"), route("GET|HEAD", "api/hidden")]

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
