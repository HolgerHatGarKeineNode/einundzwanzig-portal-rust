"""Signed steps (Nostr events, LNURL wallets), browser steps, the handoff view and the NEW mapping extras."""

import json
import os
import sys
import unittest
import urllib.parse

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from lib import flow_scenarios, secp256k1, semantic, signed_steps, write, write_scenarios  # noqa: E402

K1 = "ab" * 32


def lnurl_for(url):
    return secp256k1.bech32_encode("lnurl", url.encode())


class SignedSteps(unittest.TestCase):
    def test_lnurl_decodes_to_its_k1_and_a_broken_checksum_is_refused(self):
        lnurl = lnurl_for(f"http://portal.test/api/lnurl-auth-callback?tag=login&k1={K1}&action=login")
        self.assertEqual(signed_steps.k1_of_lnurl(lnurl.upper()), K1)
        broken = lnurl[:-1] + ("q" if lnurl[-1] != "q" else "p")
        with self.assertRaises(ValueError):
            signed_steps.k1_of_lnurl(broken)
        self.assertEqual(semantic.k1_from(K1), K1)
        self.assertEqual(semantic.k1_from(lnurl), K1)

    def test_event_carries_the_challenge_and_tampering_breaks_only_the_content(self):
        good = signed_steps.nostr_event("owner", K1, "hello", now=1_800_000_000)
        bad = signed_steps.nostr_event("owner", K1, "hello", tamper=True, now=1_800_000_000)
        self.assertEqual((good["kind"], good["tags"], good["created_at"]), (22242, [["challenge", K1]], 1_800_000_000))
        self.assertEqual((bad["sig"], bad["id"]), (good["sig"], good["id"]))
        self.assertNotEqual(bad["content"], good["content"])

    def test_fill_replaces_only_the_exact_placeholder(self):
        event = {"id": "e"}
        body = {"signed_event": "{nostr-event}", "note": "x {nostr-event}", "list": ["{nostr-event}", 1]}
        self.assertEqual(signed_steps.fill_value(body, event),
                         {"signed_event": event, "note": "x {nostr-event}", "list": [event, 1]})
        path = signed_steps.fill_path("/auth/mobile/signed/k/{nostr-event}", {"a": "b c"})
        self.assertEqual(urllib.parse.unquote(path.rsplit("/", 1)[1]), '{"a":"b c"}')
        self.assertNotIn("/", path.rsplit("/k/", 1)[1])

    def test_wallet_answer_verifies_against_its_key(self):
        q = dict(urllib.parse.parse_qsl(signed_steps.wallet_query("w", K1)))
        self.assertEqual((q["tag"], q["k1"]), ("login", K1))
        self.assertTrue(secp256k1.ecdsa_verify_der(q["key"], bytes.fromhex(K1), q["sig"]))
        self.assertFalse(secp256k1.ecdsa_verify_der(q["key"], bytes.fromhex("cd" * 32), q["sig"]))


class Routes(unittest.TestCase):
    def test_catch_all_takes_slashes_a_plain_parameter_does_not(self):
        patterns = write.parse_new_routes([{"method": "GET", "uri": "/auth/mobile/signed/{*payload}"},
                                           {"method": "GET", "uri": "/auth/mobile/complete/{k1}"}])
        self.assertEqual(write.missing_on_new([("GET", "/auth/mobile/signed/aa/%7B%7D"), ("GET", "/auth/mobile/complete/x"),
                                               ("GET", "/auth/mobile/complete/x/y")], patterns),
                         ["GET /auth/mobile/complete/x/y"])

    def test_browser_steps_need_their_route_on_new(self):
        scenario = {"steps": [{"id": "s", "kind": "browser", "method": "GET", "path": "/auth/mobile/signed/k/{nostr-event}"},
                              {"id": "l", "kind": "livewire", "method": "LIVEWIRE", "path": ""}]}
        self.assertEqual(write_scenarios.step_requests(scenario), [("GET", "/auth/mobile/signed/k/%7B%7D")])

    def test_a_browser_step_meant_for_the_fallback_needs_no_route(self):
        scenario = {"steps": [{"id": "gone", "kind": "browser", "method": "PUT", "path": "/de/settings/password",
                               "fallback": True},
                              {"id": "page", "kind": "browser", "method": "GET", "path": "/de/settings/profile"}]}
        self.assertEqual(write_scenarios.step_requests(scenario), [("GET", "/de/settings/profile")])


class Reply:
    """A scripted HTTP session: replies by (method, path prefix), records what was sent."""

    def __init__(self, routes):
        self.routes, self.sent, self.cookies = routes, [], {}

    def xsrf(self):
        return "x"

    def request(self, method, target, headers=None, body=None, step=""):
        self.sent.append((method, target, json.loads(body) if body and body[:1] in (b"{", b"[") else body, step))
        for (m, prefix), reply in self.routes.items():
            if m == method and target.startswith(prefix):
                return reply(target, headers or {}, step) if callable(reply) else reply
        return {"status": 404, "headers": [], "body": b""}


def page(props, version=None):
    doc = json.dumps({"props": props, "version": version}).replace('"', "&quot;")
    return {"status": 200, "headers": [], "body": f'<div id="app" data-page="{doc}"></div>'.encode()}


class NewMappingExtras(unittest.TestCase):
    def driver(self, spec, sid="step"):
        return semantic.SideDriver("new", 1, {"id": "s"}, {"scenarios": {"s": {sid: spec}}, "login": {}}, "t")

    def test_body_from_props_with_overrides_and_a_signed_event_over_the_page_challenge(self):
        sess = Reply({("GET", "/de/form"): page({"form": {"name": "", "city_id": None, "keep": 1}, "challenge": K1}),
                      ("POST", "/de/save"): {"status": 302, "headers": [["Location", "http://portal.test/de/done"]], "body": b""},
                      ("GET", "/de/done"): {"status": 200, "headers": [], "body": b'{"props":{}}'}})
        spec = {"page": "/de/form", "method": "POST", "path": "/de/save", "body": {"name": "N", "event": "{nostr-event}"},
                "body_from": "props.form", "challenge": "props.challenge"}
        cap = self.driver(spec).run_new({"id": "step", "nostr_event": {"as": "owner"}}, sess, {})
        sent = sess.sent[1][2]
        self.assertEqual((sent["name"], sent["city_id"], sent["keep"]), ("N", None, 1))
        self.assertEqual(sent["event"]["tags"], [["challenge", K1]])
        self.assertEqual(json.loads(cap["body"])["redirect"], "/de/done")

    def test_error_keys_are_renamed_to_the_livewire_property(self):
        sess = Reply({("GET", "/de/w"): page({}),
                      ("PUT", "/de/w/1"): {"status": 302, "headers": [["Location", "/de/w"]], "body": b""}})
        sess.routes[("GET", "/de/w")] = lambda t, h, step: ({"status": 200, "headers": [],
                                                             "body": b'{"props":{"errors":{"url":"bad"}}}'}
                                                            if step.endswith(":after") else page({}))
        spec = {"page": "/de/w", "method": "PUT", "path": "/de/w/1", "error_keys": {"url": "editUrl"}}
        cap = self.driver(spec).run_new({"id": "step"}, sess, {})
        self.assertEqual((cap["status"], json.loads(cap["body"])["errors"]), (422, ["editUrl"]))

    def test_inertia_409_with_location_is_the_browser_redirect(self):
        sess = Reply({("POST", "/login/nostr"): {"status": 409, "headers": [["X-Inertia-Location", "http://portal.test/de/dashboard"]],
                                                 "body": b""},
                      ("GET", "/de/dashboard"): {"status": 200, "headers": [], "body": b'{"props":{}}'}})
        cap = self.driver({"method": "POST", "path": "/login/nostr"}).run_new({"id": "step"}, sess, {})
        self.assertEqual((cap["status"], json.loads(cap["body"])["redirect"]), (200, "/de/dashboard"))

    def test_keep_redirect_keeps_a_redirect_to_the_same_path_with_another_query(self):
        def run(spec):
            sess = Reply({("GET", "/auth/mobile"): page({}),
                          ("POST", "/auth/mobile/switch-account"): {"status": 302, "headers": [
                              ["Location", "http://portal.test/auth/mobile?device_name=Tablet"]], "body": b""}})
            return json.loads(self.driver(spec).run_new({"id": "step"}, sess, {})["body"])["redirect"]
        spec = {"page": "/auth/mobile?device_name=Tablet&x=1", "method": "POST", "path": "/auth/mobile/switch-account"}
        self.assertIsNone(run(spec))
        self.assertEqual(run({**spec, "keep_redirect": True}), "/auth/mobile?device_name=Tablet")

    def test_get_remembers_the_page_and_follow_visits_the_url_it_names(self):
        d = semantic.SideDriver("new", 1, {"id": "s"}, {"scenarios": {"s": {
            "reset": {"method": "GET", "path": "/login"},
            "poll": {"method": "GET", "path": "/login/lightning", "follow": "url", "wallet_from": "props.k1"}}},
            "login": {"lnurl": {"callback": "/api/lnurl-auth-callback"}}}, "t")
        sess = Reply({("GET", "/login/lightning"): {"status": 200, "headers": [],
                                                    "body": json.dumps({"url": f"http://portal.test/auth/complete-lightning/{K1}"}).encode()},
                      ("GET", "/login"): {"status": 200, "headers": [], "body": json.dumps({"props": {"k1": K1}}).encode()},
                      ("GET", "/auth/complete-lightning/"): {"status": 302, "headers": [["Location", "/de/dashboard"]], "body": b""}})
        answered = []
        d.wallet = lambda label, k1, step: answered.append((label, k1)) or {"status": 200, "callback_status": "OK"}
        d.run_new({"id": "reset", "as": "g"}, sess, {})
        cap = d.run_new({"id": "poll", "as": "g", "wallet": "w"}, sess, {})
        body = json.loads(cap["body"])
        self.assertEqual(answered, [("w", K1)])
        self.assertEqual(body["followed"], {"status": 302, "redirect": "/de/dashboard"})
        self.assertEqual(body["wallet"], {"status": 200, "callback_status": "OK"})

    def test_follow_without_url_is_none(self):
        sess = Reply({("GET", "/login/lightning"): {"status": 200, "headers": [], "body": b'{"url":null}'}})
        cap = self.driver({"method": "GET", "path": "/login/lightning", "follow": "url"}).run_new({"id": "step"}, sess, {})
        self.assertIsNone(json.loads(cap["body"])["followed"])


class OldLivewireExtras(unittest.TestCase):
    def test_follow_dispatch_visits_the_dispatched_url_and_the_wallet_reads_the_snapshot_lnurl(self):
        lnurl = lnurl_for(f"http://portal.test/api/lnurl-auth-callback?tag=login&k1={K1}")
        snap = {"data": {"lnurl": lnurl, "k1": K1}, "memo": {"name": "auth.login", "id": "c1"}, "checksum": "x"}
        raw = json.dumps(snap).replace('"', "&quot;")
        html = (f'<div wire:snapshot="{raw}" wire:id="c1"></div>'
                '<script src="/livewire/livewire.js" data-csrf="t" data-update-uri="/livewire/update"></script>')
        dispatched = {"components": [{"snapshot": json.dumps(snap), "effects": {"dispatches": [
            {"name": "lightning-login-ready", "params": {"url": f"http://portal.test/auth/complete-lightning/{K1}"}}]}}]}
        sess = Reply({("GET", "/login"): {"status": 200, "headers": [], "body": html.encode()},
                      ("POST", "/livewire/update"): {"status": 200, "headers": [], "body": json.dumps(dispatched).encode()},
                      ("GET", "/auth/complete-lightning/"): {"status": 302, "headers": [["Location", "http://portal.test/de/x"]],
                                                             "body": b""}})
        d = semantic.SideDriver("old", 1, {"id": "s"}, {}, "t")
        d.sessions["g"] = sess
        answered = []
        d.wallet = lambda label, k1, step: answered.append(k1) or {"status": 200, "callback_status": "OK"}
        step = {"id": "poll", "kind": "livewire", "as": "g", "page": "/login", "component": "auth.login",
                "calls": [["checkAuth", []]], "updates": {}, "wallet": "w", "follow_dispatch": "lightning-login-ready"}
        body = json.loads(d.run(step, {})["body"])
        self.assertEqual(answered, [K1])
        self.assertEqual(body["followed"], {"status": 302, "redirect": "/de/x"})


    def livewire(self, sent_errors, reply_errors, effects):
        snap = {"data": {"acknowledgedBackup": True}, "memo": {"name": "settings.link-identity", "id": "c1", "errors": sent_errors},
                "checksum": "x"}
        raw = json.dumps(snap).replace('"', "&quot;")
        html = (f'<div wire:snapshot="{raw}" wire:id="c1"></div>'
                '<script src="/livewire/livewire.js" data-csrf="t" data-update-uri="/livewire/update"></script>')
        reply = {"components": [{"snapshot": json.dumps({**snap, "memo": {**snap["memo"], "errors": reply_errors}}),
                                 "effects": effects}]}
        sess = Reply({("GET", "/de/settings/link-identity"): {"status": 200, "headers": [], "body": html.encode()},
                      ("POST", "/livewire/update"): {"status": 200, "headers": [], "body": json.dumps(reply).encode()}})
        d = semantic.SideDriver("old", 1, {"id": "s"}, {}, "t")
        d.sessions["g"] = sess
        return d, {"id": "confirm", "kind": "livewire", "as": "g", "page": "/de/settings/link-identity",
                   "component": "settings.link-identity", "calls": [["confirmMerge", []]], "updates": {}}

    def test_an_error_bag_carried_into_a_call_that_redirects_is_stale(self):
        bag = {"acknowledgedBackup": ["Bitte bestätige"]}
        d, step = self.livewire(bag, bag, {"redirect": "http://portal.test/de/dashboard"})
        cap = d.run(step, {})
        self.assertEqual((cap["status"], json.loads(cap["body"])["errors"]), (200, []))
        # a bag the call changed is its own, redirect or not
        d, step = self.livewire(bag, {"nostr": ["x"], **bag}, {"redirect": "http://portal.test/de/dashboard"})
        self.assertEqual(json.loads(d.run(step, {})["body"])["errors"], ["nostr"])
        # without a redirect the carried bag still counts (the page shows it)
        d, step = self.livewire(bag, bag, {"html": "<div></div>"})
        self.assertEqual(d.run(step, {})["status"], 422)

    def test_update_paths_and_values_may_name_an_earlier_step(self):
        d, step = self.livewire([], [], {"html": "<p></p>"})
        captures = {"seed": {"status": 200, "body": json.dumps({"rows": [[42, "x"]]}).encode()}}
        d.run({**step, "calls": [], "updates": {"featured.{step:seed:rows.0.0}": True, "name": "{step:seed:rows.0.1}",
                                                "plain": "{x}"}}, captures)
        sent = d.sessions["g"].sent[-1][2]["components"][0]["updates"]
        self.assertEqual(sent, {"featured.42": True, "name": "x", "plain": "{x}"})

    def test_an_error_livewire_only_renders_counts_by_its_text(self):
        step_html = {"old_html_errors": {"nostr": "Die Signatur passt nicht"}}
        d, step = self.livewire([], [], {"html": "<p>Die Signatur passt nicht zu dieser Aktion.</p>"})
        cap = d.run({**step, **step_html}, {})
        self.assertEqual((cap["status"], json.loads(cap["body"])["errors"]), (422, ["nostr"]))
        d, step = self.livewire([], [], {"html": "<p>ok</p>"})
        self.assertEqual(d.run({**step, **step_html}, {})["status"], 200)


class Calibration(unittest.TestCase):
    def fails(self, failed, expected=None):
        scenario = {"steps": [], "tables": [], "expect": {"broadcasts": 0, "webhooks": 0}}
        if expected is not None:
            scenario["expect"]["failed_jobs"] = expected
        effects = {"left": {"broadcasts": [], "webhooks": []}, "left_views": {"webhooks": []}, "unattributed": 0}
        facts = {"touched": {"left": []}, "inserted": {}}
        return write.calibration(scenario, {}, facts, effects, {"failed_jobs": failed, "jobs": []})

    def test_old_failed_jobs_must_be_exactly_the_declared_ones(self):
        job = ["App\\Jobs\\FetchNostrProfileJob", "default", "Illuminate\\Database\\Eloquent\\ModelNotFoundException"]
        self.assertEqual(self.fails([]), [])
        self.assertEqual(len(self.fails([job])), 1)
        self.assertEqual(self.fails([job], [job]), [])
        self.assertEqual(len(self.fails([], [job])), 1)


class ProposedEntries(unittest.TestCase):
    def test_approved_by_is_allowed_other_keys_are_not(self):
        from lib import accepted
        entry = {"scenario": "s", "where": "db:users", "reason": "r", "approved": "2026-12-04",
                 "approved_by": "console (proposed by test-engineer, pending)"}
        accepted.WriteAccepted([entry])
        with self.assertRaises(ValueError):
            accepted.WriteAccepted([{**entry, "approver": "x"}])


class BrowserSteps(unittest.TestCase):
    def test_handoff_view_masks_the_token_and_names_its_user(self):
        d = semantic.SideDriver("new", 1, {"id": "s"}, {}, "t")
        sent = []

        def fake_send(port, method, path, headers, ip, label, body=None):
            sent.append(headers["Authorization"])
            return {"status": 200, "headers": [], "body": b'{"data":{"id":42}}'}

        original = semantic.send
        semantic.send = fake_send
        try:
            token = "7|" + "a" * 40
            json_page = {"status": 200, "headers": [],
                         "body": ('{"deepLink":"einundzwanzig:\\/\\/auth?token=' + token.replace("|", "%7C") + '"}').encode()}
            view = d.handoff_view(json_page, "h")
            none = d.handoff_view({"status": 302, "headers": [], "body": b""}, "h")
        finally:
            semantic.send = original
        self.assertEqual(view, {"deep_link": "einundzwanzig://auth?token=<token>", "token_shape": True,
                                "token_user": {"status": 200, "id": 42}})
        self.assertEqual(sent, [f"Bearer {token}"])
        self.assertEqual(none, {"deep_link": None})


class FlowScenarios(unittest.TestCase):
    CTX = {"meetup": 2, "owner": 1, "meetup_slug": "m", "stranger": 4, "revoker": 5, "candidate": 6, "board": 7,
           "event": 3, "city": 1, "tag_editor_npub": "npub1x"}

    def test_events_are_signed_at_send_time_never_in_the_plan(self):
        text = json.dumps(flow_scenarios.scenarios(self.CTX))
        self.assertNotIn('"sig"', text)
        self.assertIn("{nostr-event}", text)

    def test_no_tag_scenario_without_the_editor_npub(self):
        ids = [s["id"] for s in flow_scenarios.scenarios({**self.CTX, "tag_editor_npub": None})]
        self.assertNotIn("tags:livewire-moderation", ids)


if __name__ == "__main__":
    unittest.main()
