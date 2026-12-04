"""Unit tests for the session driver and the semantic steps (logins, Livewire, NEW mapping gate)."""

import html
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import semantic, session, write_scenarios  # noqa: E402
from lib.errors import HarnessError  # noqa: E402

CTX = {"meetup": 2, "owner": 1, "meetup_slug": "m", "stranger": 4, "revoker": 5, "candidate": 6, "board": 7,
       "event": 3, "closed_event": None, "country": 1, "city": 1, "lecturer": 1, "course": 1, "subscription": None,
       "first_token_id": 10, "service": 1, "service_owner": 750, "service_slug": "svc",
       "meetup_name": "M", "city_name": "C", "lecturer_name": "L", "course_name": "K",
       "board_npub": "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6",
       "tag_editor_npub": "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6"}


def lw_page(*snapshots):
    attrs = "".join(f'<div wire:snapshot="{html.escape(json.dumps(s))}" wire:id="x"></div>' for s in snapshots)
    return (f"<html><body>{attrs}<script src=\"/livewire/livewire.js\" data-csrf=\"tok&amp;1\" "
            f"data-update-uri=\"/livewire-abc/update\" data-navigate-once=\"true\"></script></body></html>")


class LivewirePage(unittest.TestCase):
    def test_csrf_uri_and_component_snapshot(self):
        login = {"data": {"k1": "ab" * 32, "nostrChallenge": "ch", "items": [[1, 2], {"s": "arr"}]},
                 "memo": {"name": "auth.login"}, "checksum": "c"}
        other = {"data": {}, "memo": {"name": "language-select"}, "checksum": "d"}
        csrf, uri, snaps = session.livewire_page(lw_page(other, login))
        self.assertEqual((csrf, uri), ("tok&1", "/livewire-abc/update"))
        snap = session.component(snaps, "auth.login")
        self.assertEqual(session.snapshot_value(snap, "nostrChallenge"), "ch")
        self.assertEqual(session.snapshot_value(snap, "items"), [1, 2])
        self.assertEqual(json.loads(snap["_raw"])["checksum"], "c")
        body = json.loads(session.livewire_body(csrf, snap, [semantic_call()]))
        self.assertEqual(body["_token"], "tok&1")
        self.assertEqual(body["components"][0]["snapshot"], snap["_raw"])
        self.assertEqual(body["components"][0]["calls"], [{"path": "", "method": "__dispatch",
                                                          "params": ["nostrLoggedIn", {"signedEvent": {}}]}])

    def test_missing_component_or_script_is_a_harness_error(self):
        with self.assertRaises(HarnessError):
            session.component(session.livewire_page(lw_page({"data": {}, "memo": {"name": "a"}}))[2], "b")
        with self.assertRaises(HarnessError):
            session.livewire_page("<html></html>")


def semantic_call():
    return session.dispatch_call("nostrLoggedIn", {"signedEvent": {}})


class InertiaPage(unittest.TestCase):
    def test_attribute_and_script_forms(self):
        page = {"component": "Auth/Login", "props": {"k1": "ab", "nostrChallenge": "c"}, "version": "v1"}
        attr = f'<div id="app" data-page="{html.escape(json.dumps(page))}"></div>'
        script = f'<script data-page="app" type="application/json">{json.dumps(page)}</script>'
        for doc in (attr, script):
            self.assertEqual(session.dotted(session.inertia_page(doc), "props.nostrChallenge"), "c")
        with self.assertRaises(HarnessError):
            session.inertia_page("<div></div>")


class Cookies(unittest.TestCase):
    def test_jar_follows_set_cookie_and_deletion(self):
        s = session.Session(1, "127.0.0.2", "t")
        s.absorb([["Set-Cookie", "laravel_session=abc; path=/; httponly"], ["Set-Cookie", "XSRF-TOKEN=a%3Db; path=/"]])
        self.assertEqual(s.cookie_header(), "XSRF-TOKEN=a%3Db; laravel_session=abc")
        self.assertEqual(s.xsrf(), "a=b")
        s.absorb([["Set-Cookie", "laravel_session=deleted; expires=Thu, 01 Jan 1970 00:00:01 GMT; Max-Age=0"]])
        self.assertNotIn("laravel_session", s.cookies)

    def test_local_path(self):
        self.assertEqual(session.local_path("http://portal.test/de/dashboard?x=1"), "/de/dashboard?x=1")
        self.assertIsNone(session.local_path(None))


class InertiaAssetVersion(unittest.TestCase):
    """With built assets NEW's version is the manifest hash; a visit without it answers 409."""

    def run_with(self, responses):
        sent = []

        def fake_send(port, method, target, headers, ip, label, body):
            sent.append(dict(headers))
            status, hdrs = responses[min(len(sent), len(responses)) - 1]
            return {"status": status, "headers": hdrs, "body": b"{}"}

        original, session.send = session.send, fake_send
        try:
            cap = session.Session(1, "127.0.0.2", "t").request("GET", "/login", {"X-Inertia": "true"})
        finally:
            session.send = original
        return cap, sent

    def test_version_conflict_is_retried_once_with_the_servers_version(self):
        cap, sent = self.run_with([(409, [["X-Inertia-Version", "h1"], ["X-Inertia-Location", "/login"]]),
                                   (200, [])])
        self.assertEqual(cap["status"], 200)
        self.assertEqual([h.get("X-Inertia-Version") for h in sent], [None, "h1"])

    def test_a_full_page_redirect_is_not_retried(self):
        cap, sent = self.run_with([(409, [["X-Inertia-Location", "https://example.test/x"]])])
        self.assertEqual((cap["status"], len(sent)), (409, 1))

    def test_a_persistent_conflict_stops_after_one_retry(self):
        cap, sent = self.run_with([(409, [["X-Inertia-Version", "h1"]])])
        self.assertEqual((cap["status"], len(sent)), (409, 2))


class Outcomes(unittest.TestCase):
    STEP = {"id": "s"}

    def body(self, cap):
        return json.loads(cap["body"])

    def test_done_validation_and_forbidden(self):
        done = semantic.outcome(self.STEP, 200, "/de/services")
        self.assertEqual((done["status"], self.body(done)["redirect_segments"]), (200, ["de", "services"]))
        invalid = semantic.outcome(self.STEP, 200, None, ["form.url_clearnet"])
        self.assertEqual((invalid["status"], self.body(invalid)["errors"]), (422, ["form.url_clearnet"]))
        forbidden = semantic.outcome(self.STEP, 403, "/x")
        self.assertEqual((forbidden["status"], self.body(forbidden)["redirect"]), (403, None))
        self.assertEqual(done["target"], "semantic:s")

    def test_login_comparison_ignores_protocol_specific_submit_status(self):
        old = {"login_page": 200, "submit": 200, "redirect": "/de/dashboard", "after": {"status": 200}, "ok": True}
        new = {**old, "submit": 302}
        self.assertEqual(session.comparable(old), session.comparable(new))
        self.assertNotEqual(session.comparable(old), session.comparable({**old, "ok": False}))

    def test_step_reference_in_params(self):
        caps = {"store": {"body": json.dumps({"data": {"id": 41}}).encode()}}
        self.assertEqual(semantic.resolve_param("{step:store:data.id}", caps), 41)
        self.assertEqual(semantic.resolve_param(7, caps), 7)
        self.assertEqual(semantic.resolve_param("plain", caps), "plain")


class FakeSession:
    def __init__(self, page_html, replies):
        self.page_html, self.replies, self.sent = page_html, list(replies), []

    def request(self, method, target, headers=None, body=None, step=""):
        self.sent.append((method, target, json.loads(body) if body else None))
        if method == "GET":
            return {"status": 200, "headers": [], "body": self.page_html.encode()}
        status, comp = self.replies.pop(0)
        return {"status": status, "headers": [], "body": json.dumps({"components": [comp]}).encode()}


class OldLivewireSteps(unittest.TestCase):
    def driver(self, fake):
        d = semantic.SideDriver("old", 1, {"id": "s"}, {}, "t")
        d.sessions["owner"] = fake
        return d

    def step(self, sid, **kw):
        return {"id": sid, "kind": "livewire", "as": "owner", "page": "/de/x", "component": "c",
                "calls": [["save", []]], "updates": {}, **kw}

    def test_page_loaded_once_and_next_step_posts_returned_snapshot(self):
        first = {"data": {"n": 1}, "memo": {"name": "c", "errors": {"form.name": ["required"]}}}
        second = {"data": {"n": 2}, "memo": {"name": "c"}}
        fake = FakeSession(lw_page({"data": {"n": 0}, "memo": {"name": "c"}}),
                           [(200, {"snapshot": json.dumps(first), "effects": {}}),
                            (200, {"snapshot": json.dumps(second), "effects": {"redirect": "http://portal.test/de/done"}}),
                            (200, {"snapshot": json.dumps(second), "effects": {}})])
        d = self.driver(fake)
        a = d.run(self.step("a"), {})
        b = d.run(self.step("b"), {})
        self.assertEqual([m for m, _t, _b in fake.sent], ["GET", "POST", "POST"])
        self.assertEqual(json.loads(fake.sent[2][2]["components"][0]["snapshot"])["data"], {"n": 1})
        self.assertEqual((a["status"], json.loads(a["body"])["errors"]), (422, ["form.name"]))
        self.assertEqual((b["status"], json.loads(b["body"])["redirect"]), (200, "/de/done"))
        d.run(self.step("c"), {})  # after a redirect the browser left the page: loaded again
        self.assertEqual(fake.sent[3][0], "GET")

    def invalid_save(self, scenario):
        snap = {"data": {}, "memo": {"name": "c", "errors": {"form.name": ["required"], "contact.form.x": ["bad"]}}}
        fake = FakeSession(lw_page({"data": {}, "memo": {"name": "c"}}),
                           [(200, {"snapshot": json.dumps(snap), "effects": {}})])
        d = semantic.SideDriver("old", 1, scenario, {}, "t")
        d.sessions["owner"] = fake
        return d.run(self.step("a"), {})

    def test_declared_error_prefix_is_stripped_from_old_keys_that_start_with_it(self):
        cap = self.invalid_save({"id": "s", "old_error_prefix": "form."})
        self.assertEqual((cap["status"], json.loads(cap["body"])["errors"]), (422, ["contact.form.x", "name"]))

    def test_undeclared_scenario_keeps_the_prefix_and_still_differs_from_new(self):
        cap = self.invalid_save({"id": "s"})
        self.assertEqual(json.loads(cap["body"])["errors"], ["contact.form.x", "form.name"])
        new = semantic.outcome({"id": "a"}, 200, None, ["contact.form.x", "name"])
        self.assertNotEqual(cap["body"], new["body"])

    def test_forbidden_update_drops_page_state(self):
        fake = FakeSession(lw_page({"data": {}, "memo": {"name": "c"}}), [(403, {}), (200, {"snapshot": "{}", "effects": {}})])
        d = self.driver(fake)
        self.assertEqual(d.run(self.step("a"), {})["status"], 403)
        d.run(self.step("b"), {})
        self.assertEqual([m for m, _t, _b in fake.sent], ["GET", "POST", "GET", "POST"])


class NewInertiaSteps(unittest.TestCase):
    """A NEW redirect back to the mapped page is Livewire's in-place re-render; any other redirect compares."""

    class Session:
        def __init__(self, location):
            self.location, self.sent = location, []

        def xsrf(self):
            return None

        def request(self, method, target, headers=None, body=None, step=""):
            self.sent.append((method, target))
            if method == "GET":
                return {"status": 200, "headers": [], "body": b'<div data-page="{&quot;props&quot;:{}}"></div>'
                        if not step.endswith(":after") else json.dumps({"props": {}}).encode()}
            return {"status": 302, "headers": [["Location", f"http://portal.test{self.location}"]], "body": b""}

    def run_step(self, location, page="/de/dashboard"):
        mapping = {"scenarios": {"s": {"add": {"page": page, "method": "POST", "path": "/de/dashboard/meetups",
                                                "body": {"selectedMeetupId": 2}}}}}
        driver = semantic.SideDriver("new", 1, {"id": "s"}, mapping, "t")
        return json.loads(driver.run_new({"id": "add"}, self.Session(location), {})["body"])

    def test_redirect_back_to_the_page_is_no_redirect(self):
        body = self.run_step("/de/dashboard?tab=meetups")
        self.assertEqual((body["ok"], body["redirect"], body["redirect_segments"]), (True, None, []))

    def test_redirect_to_another_page_still_compares(self):
        body = self.run_step("/de/meetup-edit/2")
        self.assertEqual((body["redirect"], body["redirect_segments"]), ("/de/meetup-edit/2", ["de", "meetup-edit", "2"]))

    def test_old_redirect_against_new_redirect_back_is_a_difference(self):
        new = self.run_step("/de/dashboard")
        old = json.loads(semantic.outcome({"id": "add"}, 200, "/de/dashboard")["body"])
        self.assertNotEqual(old, new)

    class VersionedSession(Session):
        """Inertia with an asset version: a GET with X-Inertia but another (or no) version answers 409."""

        def request(self, method, target, headers=None, body=None, step=""):
            self.sent.append((method, target, dict(headers or {})))
            if method != "GET":
                return {"status": 302, "headers": [["Location", f"http://portal.test{self.location}"]], "body": b""}
            if not step.endswith(":after"):
                return {"status": 200, "headers": [],
                        "body": b'<div data-page="{&quot;props&quot;:{},&quot;version&quot;:&quot;v1&quot;}"></div>'}
            if (headers or {}).get("X-Inertia-Version") != "v1":
                return {"status": 409, "headers": [["X-Inertia-Location", self.location]], "body": b""}
            return {"status": 200, "headers": [], "body": json.dumps({"props": {"errors": {"name": "x"}}}).encode()}

    def test_errors_after_a_redirect_back_are_read_with_the_page_version(self):
        mapping = {"scenarios": {"s": {"add": {"page": "/de/service-create", "method": "POST", "path": "/de/services",
                                                "body": {}}}}}
        driver = semantic.SideDriver("new", 1, {"id": "s"}, mapping, "t")
        sess = self.VersionedSession("/de/service-create")
        cap = driver.run_new({"id": "add"}, sess, {})
        after = [h for m, t, h in sess.sent if m == "GET"][-1]
        self.assertEqual(after.get("X-Inertia-Version"), "v1")
        self.assertEqual((cap["status"], json.loads(cap["body"])["errors"]), (422, ["name"]))


class NewLoginOutcomes(unittest.TestCase):
    """A NEW login that lands back on the login page is a refusal, shaped like OLD's (no redirect, no follow-up)."""

    class Session:
        def __init__(self, submit_location, complete_location=None):
            self.submit_location, self.complete_location, self.sent = submit_location, complete_location, []

        def xsrf(self):
            return None

        def request(self, method, target, headers=None, body=None, step=""):
            self.sent.append((method, target, step))
            if step == "login-page":
                return {"status": 200, "headers": [],
                        "body": b'<div data-page="{&quot;props&quot;:{&quot;nostrChallenge&quot;:&quot;c&quot;,'
                                b'&quot;k1&quot;:&quot;' + b"ab" * 32 + b'&quot;}}"></div>'}
            if step == "nostr-submit":
                return {"status": 302, "headers": [["Location", f"http://portal.test{self.submit_location}"]], "body": b""}
            if step == "lnurl-callback":
                return {"status": 200, "headers": [], "body": json.dumps({"status": "OK"}).encode()}
            if step == "lnurl-complete":
                return {"status": 302, "headers": [["Location", f"http://portal.test{self.complete_location}"]],
                        "body": b""}
            return {"status": 200, "headers": [], "body": b""}

    NOSTR = {"page": "/login", "challenge": "props.nostrChallenge",
             "submit": {"method": "POST", "path": "/login/nostr", "field": "signed_event"}}
    LNURL = {"page": "/login", "k1": "props.k1", "callback": "/api/lnurl-auth-callback",
             "complete": "/auth/complete-lightning/{k1}"}

    def test_redirect_back_to_the_login_page_is_a_refused_nostr_login(self):
        sess = self.Session("/login?retry=1")
        out = session.new_nostr_login(sess, "stranger", self.NOSTR, tamper=True)
        self.assertEqual((out["ok"], out["redirect"], out["after"]), (False, None, None))
        self.assertNotIn("after-login", [s for _m, _t, s in sess.sent])
        old_refusal = {"login_page": 200, "submit": 200, "redirect": None, "after": None, "ok": False}
        self.assertEqual(session.comparable(out), session.comparable(old_refusal))

    def test_redirect_elsewhere_is_still_a_nostr_login(self):
        out = session.new_nostr_login(self.Session("/de/dashboard"), "owner", self.NOSTR)
        self.assertEqual((out["ok"], out["redirect"], out["after"]["status"]), (True, "/de/dashboard", 200))

    def test_lnurl_completion_back_on_the_login_page_is_refused(self):
        sess = self.Session(None, "/login")
        out = session.new_lnurl_login(sess, "lnurl-new", sess, self.LNURL)
        self.assertEqual((out["ok"], out["redirect"], out["after"]), (False, None, None))
        sess = self.Session(None, "/de/dashboard")
        self.assertTrue(session.new_lnurl_login(sess, "lnurl-new", sess, self.LNURL)["ok"])


class MappingGate(unittest.TestCase):
    def scenarios(self):
        return write_scenarios.scenarios(CTX)

    def full_mapping(self, value=None):
        ids = [s["id"] for s in self.scenarios() if any(st.get("kind") == "livewire" for st in s["steps"])]
        return {"login": {"nostr": None, "lnurl": None}, "scenarios": {i: value for i in ids}}

    def test_every_livewire_scenario_needs_a_key(self):
        mapping = self.full_mapping()
        self.assertEqual(semantic.mapping_problems(self.scenarios(), mapping), [])
        dropped = sorted(mapping["scenarios"])[0]
        del mapping["scenarios"][dropped]
        self.assertTrue(any(dropped in p for p in semantic.mapping_problems(self.scenarios(), mapping)))

    def test_stale_key_and_missing_step_reported(self):
        mapping = self.full_mapping()
        mapping["scenarios"]["tags:gone"] = None
        mapping["scenarios"]["settings:api-tokens"] = {"create": {"path": "/x"}}
        problems = semantic.mapping_problems(self.scenarios(), mapping)
        self.assertTrue(any("tags:gone" in p for p in problems))
        self.assertTrue(any("settings:api-tokens lacks" in p and "delete-own" in p for p in problems))

    def test_login_flows_must_be_keyed(self):
        mapping = self.full_mapping()
        del mapping["login"]["lnurl"]
        self.assertTrue(any("'lnurl'" in p for p in semantic.mapping_problems(self.scenarios(), mapping)))

    def test_not_implemented_until_mapped(self):
        by_id = {s["id"]: s for s in self.scenarios()}
        mapping = self.full_mapping()
        self.assertIn("login.nostr", semantic.not_implemented_reason(by_id["auth:nostr-login"], mapping))
        self.assertIn("scenarios.settings:api-tokens", semantic.not_implemented_reason(by_id["settings:api-tokens"], mapping))
        mapping["login"]["nostr"] = {"page": "/login"}
        mapping["scenarios"]["settings:api-tokens"] = {"x": {}}
        self.assertIsNone(semantic.not_implemented_reason(by_id["auth:nostr-login"], mapping))
        self.assertIsNone(semantic.not_implemented_reason(by_id["settings:api-tokens"], mapping))
        self.assertIn("login.lnurl", semantic.not_implemented_reason(by_id["auth:lnurl-login"], mapping))

    def test_repo_mapping_passes_the_gate_for_a_full_context(self):
        here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        self.assertEqual(semantic.mapping_problems(self.scenarios(), semantic.load_mapping(here)), [])

    def test_semantic_steps_carry_no_route(self):
        by_id = {s["id"]: s for s in self.scenarios()}
        self.assertEqual(write_scenarios.step_requests(by_id["auth:lnurl-login"]), [])
        self.assertEqual(write_scenarios.step_requests(by_id["admin:webhooks"]),
                         [("POST", "/api/webhook-subscriptions"), ("POST", "/api/webhook-subscriptions")])



class VisitSteps(unittest.TestCase):
    class Session:
        def __init__(self):
            self.sent = []

        def request(self, method, target, headers=None, body=None, step=""):
            self.sent.append((method, target, headers))
            return {"status": 302, "headers": [["Location", "http://portal.test/de/meetup"]], "body": b""}

    def test_same_get_on_both_sides_with_the_referer_and_only_status_and_redirect_compared(self):
        step = {"id": "switch", "kind": "visit", "as": "owner", "path": "/change_lang_country/pl-PL",
                "referer": "/de/meetup"}
        for kind in ("old", "new"):
            fake = self.Session()
            driver = semantic.SideDriver(kind, 1, {"id": "s"}, {"login": {}, "scenarios": {}}, "t")
            driver.sessions["owner"] = fake
            cap = driver.run(step, {})
            self.assertEqual(fake.sent, [("GET", "/change_lang_country/pl-PL", {"Referer": "http://portal.test/de/meetup"})])
            self.assertEqual((cap["status"], json.loads(cap["body"])), (302, {"redirect": "/de/meetup"}))

    def test_a_visit_needs_the_nostr_login_and_no_scenario_mapping(self):
        scenario = {"id": "navigation:lang-country-switch", "steps": [{"id": "switch", "kind": "visit"}]}
        self.assertIn("login.nostr", semantic.not_implemented_reason(scenario, {"login": {}, "scenarios": {}}))
        self.assertIsNone(semantic.not_implemented_reason(scenario, {"login": {"nostr": {}}, "scenarios": {}}))
        self.assertEqual(write_scenarios.step_requests(scenario), [])


if __name__ == "__main__":
    unittest.main()
