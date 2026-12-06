"""Unit tests for the write runner: NEW route matching, step references, side-effect views, calibration, probe."""

import hashlib
import hmac
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import semantic, write, write_scenarios  # noqa: E402

T0, T1 = 1_800_000_000.0, 1_800_000_010.0


def capture(status=200, body=None, t0=T0, t1=T0 + 0.2, target="/x"):
    raw = json.dumps(body).encode() if body is not None else b""
    return {"status": status, "headers": [["Content-Type", "application/json"]], "body": raw, "t0": t0, "t1": t1,
            "request_host": "portal.test", "target": target}


class NewRoutes(unittest.TestCase):
    ROUTES = write.parse_routes([{"methods": ["GET", "HEAD"], "uri": "/api/meetup-events"},
                                     {"methods": ["POST"], "uri": "/api/meetup-events"},
                                     {"methods": ["PATCH"], "uri": "/api/meetup-events/{meetup_event}"}])

    def test_parameters_match_any_segment_but_not_across_slashes(self):
        self.assertEqual(write.missing_routes([("POST", "/api/meetup-events"), ("PATCH", "/api/meetup-events/42")],
                                              self.ROUTES), [])
        self.assertEqual(write.missing_routes([("PATCH", "/api/meetup-events/42/rsvp")], self.ROUTES),
                         ["PATCH /api/meetup-events/42/rsvp"])

    def test_method_must_match(self):
        self.assertEqual(write.missing_routes([("DELETE", "/api/meetup-events/1")], self.ROUTES),
                         ["DELETE /api/meetup-events/1"])

    def test_every_scenario_is_not_implemented_against_a_read_only_route_list(self):
        ctx = {"meetup": 2, "owner": 1, "meetup_slug": "m", "stranger": 4, "revoker": 5, "candidate": 6, "event": 9, "closed_event": 8,
               "country": 1, "city": 3, "lecturer": 1, "course": 1, "subscription": 2, "first_token_id": 1, "meetup_name": "M", "city_name": "C", "lecturer_name": "L", "course_name": "K"}
        read_only = write.parse_routes([{"methods": ["GET", "HEAD"], "uri": "/api/{any}"}])
        empty = {"login": {"nostr": None, "lnurl": None}, "scenarios": {}}
        for scenario in write_scenarios.scenarios(ctx):
            # Semantic steps have no route; an empty NEW mapping must hold them back instead.
            self.assertTrue(write.missing_routes(write_scenarios.step_requests(scenario), read_only)
                            or semantic.not_implemented_reason(scenario, empty), scenario["id"])


class StepReferences(unittest.TestCase):
    def test_reference_reads_the_same_sides_earlier_response(self):
        caps = {"store": capture(201, {"data": {"id": 77}})}
        self.assertEqual(write.resolve_path("/api/meetup/{step:store:data.id}", caps), "/api/meetup/77")
        self.assertEqual(write.resolve_path("/api/meetup/{step:store:data.nope}", caps), "/api/meetup/missing-reference")
        with self.assertRaises(Exception):
            write.resolve_path("/api/meetup/{step:later:data.id}", caps)


class Responses(unittest.TestCase):
    SCENARIO = {"steps": [{"id": "store", "random_keys": ["secret"]}, {"id": "update", "random_keys": []}]}

    def test_random_keys_and_earlier_timestamps_of_the_same_side(self):
        created_left, created_right = "2027-01-15T08:00:00+00:00", "2027-01-15T08:01:40+00:00"
        left = {"store": capture(201, {"data": {"id": 1, "secret": "aaa"}}),
                "update": capture(200, {"data": {"id": 1, "created_at": created_left}}, t0=T0 + 5, t1=T0 + 5.2)}
        right = {"store": capture(201, {"data": {"id": 1, "secret": "bbb"}}, t0=T0 + 100, t1=T0 + 100.2),
                 "update": capture(200, {"data": {"id": 1, "created_at": created_right}}, t0=T0 + 105, t1=T0 + 105.2)}
        windows = {"left": (T0, T0 + 6), "right": (T0 + 100, T0 + 106)}
        self.assertEqual(write.response_differences(self.SCENARIO, left, right, windows), [])
        right["update"] = capture(200, {"data": {"id": 2, "created_at": created_right}}, t0=T0 + 105, t1=T0 + 105.2)
        diffs = write.response_differences(self.SCENARIO, left, right, windows)
        self.assertEqual([(d["where"], d["part"], d["path"]) for d in diffs], [("response:update", "body", "$.data.id")])


class SideEffects(unittest.TestCase):
    def webhook(self, body, ts=str(int(T0 + 1)), secret="s3cret", signature=None):
        raw = json.dumps(body).encode()
        sig = signature or hmac.new(secret.encode(), ts.encode() + b"." + raw, hashlib.sha256).hexdigest()
        return {"side": "left", "path": "/parity-webhook/2", "body": raw,
                "headers": {"content-type": "application/json", "x-portal-event": "meetup-event.created",
                            "x-portal-delivery": "9", "x-portal-timestamp": ts, "x-portal-signature": sig,
                            "user-agent": "GuzzleHttp/7"}}

    def test_webhook_signature_verified_and_timestamp_window(self):
        body = {"action": "created", "occurred_at": "2027-01-15T08:00:01+00:00"}
        view = write.webhook_view([self.webhook(body)], (T0, T1), "s3cret")[0]
        self.assertEqual(view["headers"]["x-portal-signature"], "<valid>")
        self.assertEqual(view["headers"]["x-portal-timestamp"], "<now>")
        self.assertEqual(view["body"]["occurred_at"], "<now>")
        self.assertNotIn("user-agent", view["headers"])
        forged = write.webhook_view([self.webhook(body, signature="0" * 64)], (T0, T1), "s3cret")[0]
        self.assertEqual(forged["headers"]["x-portal-signature"], "<invalid>")
        stale = write.webhook_view([self.webhook(body, ts=str(int(T0 - 60)))], (T0, T1), "s3cret")[0]
        self.assertEqual(stale["headers"]["x-portal-timestamp"], str(int(T0 - 60)))

    def test_broadcast_view_hides_the_app_id_and_parses_data(self):
        item = {"side": "left", "path": "/apps/parity-left/events",
                "event": {"name": "meetup.updated", "channels": ["portal"], "data": json.dumps({"updated_at": "2027-01-15T08:00:02Z"})}}
        view = write.broadcast_view([item], (T0, T1))[0]
        self.assertEqual(view, {"path": "/apps/<app>/events", "name": "meetup.updated", "channels": ["portal"],
                                "socket_id": None, "data": {"updated_at": "<now>"}})

    def broadcast(self, event):
        item = {"side": "left", "path": "/apps/parity-left/events", "event": {"name": "city.created", "data": "{}", **event}}
        return write.broadcast_view([item], (T0, T1))[0]["channels"]

    def test_a_single_channel_equals_a_list_of_one(self):
        self.assertEqual(self.broadcast({"channel": "portal"}), self.broadcast({"channels": ["portal"]}))

    def test_a_different_single_channel_still_differs(self):
        self.assertNotEqual(self.broadcast({"channel": "meetup-events"}), self.broadcast({"channels": ["portal"]}))

    def test_both_keys_compare_raw(self):
        both = self.broadcast({"channel": "portal", "channels": ["portal"]})
        self.assertEqual(both, {"channel": "portal", "channels": ["portal"]})
        self.assertNotEqual(both, self.broadcast({"channels": ["portal"]}))

    def test_list_differences_count_and_part(self):
        a = [{"name": "x", "data": {"a": 1}}]
        self.assertEqual(write.list_differences("broadcast", a, []),
                         [{"where": "broadcast", "kind": "count", "path": "", "left": 1, "right": 0}])
        diffs = write.list_differences("broadcast", a, [{"name": "x", "data": {"a": 2}}])
        self.assertEqual([(d["kind"], d["path"]) for d in diffs], [("data", "[0].data.a")])


class Calibration(unittest.TestCase):
    SCENARIO = {"steps": [{"id": "store", "expect_status": 201}], "tables": ["meetup_events", "cities"],
                "expect": {"inserted": {"meetup_events": 1}, "untouched": ["cities"], "broadcasts": "min:1", "webhooks": 0}}

    def effects(self, broadcasts=1, webhooks=0, signature="<valid>", unattributed=0):
        return {"left": {"broadcasts": [{}] * broadcasts, "webhooks": [{}] * webhooks},
                "left_views": {"webhooks": [{"headers": {"x-portal-signature": signature}}] * webhooks},
                "unattributed": unattributed}

    def facts(self, touched=("meetup_events", "api_changes"), inserted=1):
        return {"touched": {"left": list(touched)}, "inserted": {"meetup_events": [inserted, inserted]}}

    def test_all_expectations_met(self):
        self.assertEqual(write.calibration(self.SCENARIO, {"store": capture(201)}, self.facts(), self.effects(),
                                           {"jobs": [], "failed_jobs": []}), [])

    def test_each_expectation_fails_on_its_own(self):
        q = {"jobs": [], "failed_jobs": []}
        cases = [
            ({"store": capture(200)}, self.facts(), self.effects(), q, "the reference answered 200"),
            ({"store": capture(201)}, self.facts(touched=("meetup_events", "users")), self.effects(), q, "undeclared tables ['users']"),
            ({"store": capture(201)}, self.facts(inserted=2), self.effects(), q, "inserted 2 rows into meetup_events"),
            ({"store": capture(201)}, self.facts(touched=("meetup_events", "cities")), self.effects(), q, "the reference touched cities"),
            ({"store": capture(201)}, self.facts(), self.effects(broadcasts=0), q, "0 broadcasts"),
            ({"store": capture(201)}, self.facts(), self.effects(webhooks=1), q, "1 webhooks"),
            ({"store": capture(201)}, self.facts(), self.effects(unattributed=1), q, "outside a drain window"),
            ({"store": capture(201)}, self.facts(), self.effects(), {"jobs": [["X", "default"]], "failed_jobs": []}, "left jobs"),
            ({"store": capture(201)}, self.facts(), self.effects(), {"jobs": [], "failed_jobs": [["X", "default", "E"]]}, "failed jobs"),
        ]
        for left, facts, effects, queue, needle in cases:
            fails = write.calibration(self.SCENARIO, left, facts, effects, queue)
            self.assertEqual(len(fails), 1, needle)
            self.assertIn(needle, fails[0])

    def test_invalid_reference_signature_is_a_calibration_failure(self):
        scenario = {**self.SCENARIO, "expect": {"webhooks": 1}}
        fails = write.calibration(scenario, {"store": capture(201)}, self.facts(), self.effects(webhooks=1, signature="<invalid>"),
                                  {"jobs": [], "failed_jobs": []})
        self.assertEqual(len(fails), 1)
        self.assertIn("signature", fails[0])


class Probe(unittest.TestCase):
    def result(self, reported, calibration=()):
        return {"planted": {"expect": [["db:t", "c"], ["broadcast", "count"]], "control": [["db:t", "ts"]]},
                "differences": reported, "calibration_failures": list(calibration)}

    def test_pass_only_when_exactly_the_planted_set_is_reported(self):
        planted = [{"where": "db:t", "kind": "inserted", "column": "c"}, {"where": "broadcast", "kind": "count"}]
        self.assertTrue(write.probe_verdict(self.result(planted))["ok"])
        self.assertFalse(write.probe_verdict(self.result(planted[:1]))["ok"])
        self.assertFalse(write.probe_verdict(self.result(planted + [{"where": "webhook", "kind": "body"}]))["ok"])
        control = planted + [{"where": "db:t", "kind": "updated", "column": "ts"}]
        verdict = write.probe_verdict(self.result(control))
        self.assertFalse(verdict["ok"])
        self.assertEqual(verdict["control_reported"], [("db:t", "ts")])
        self.assertFalse(write.probe_verdict(self.result(planted, ["x"]))["ok"])


class Scenarios(unittest.TestCase):
    CTX = {"meetup": 2, "owner": 1, "meetup_slug": "m", "stranger": 4, "revoker": 5, "candidate": 6, "event": 9, "closed_event": None,
           "country": 1, "city": 3, "lecturer": 1, "course": 1, "subscription": 2, "first_token_id": 10,
           "meetup_name": "M", "city_name": "C", "lecturer_name": "L", "course_name": "K"}

    def test_ids_unique_steps_unique_and_tokens_known(self):
        scenarios = write_scenarios.scenarios(self.CTX)
        ids = [s["id"] for s in scenarios]
        self.assertEqual(len(ids), len(set(ids)))
        for s in scenarios:
            steps = [st["id"] for st in s["steps"]]
            self.assertEqual(len(steps), len(set(steps)), s["id"])
            self.assertTrue(all(st["auth"] in (None, *write_scenarios.TOKEN_USERS) for st in s["steps"]), s["id"])
            self.assertTrue(s["covers"], s["id"])

    def test_fixture_sql_is_the_same_text_every_time(self):
        tokens = write_scenarios.mint_tokens(self.CTX)
        a = write_scenarios.fixture_sql(self.CTX, tokens, "https://203.0.113.10:8443/x", "eyJpdiI6x")
        self.assertEqual(a, write_scenarios.fixture_sql(self.CTX, tokens, "https://203.0.113.10:8443/x", "eyJpdiI6x"))
        self.assertNotIn("now()", a)
        self.assertEqual([t["id"] for t in tokens.values()], [10, 11, 12])


if __name__ == "__main__":
    unittest.main()
