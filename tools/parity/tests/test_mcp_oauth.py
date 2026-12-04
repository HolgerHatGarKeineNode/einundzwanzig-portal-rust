"""Unit tests for the MCP/OAuth write scope: step references into tool results, typed body references, MCP text
expansion, random headers, the masked OAuth outcomes and the random-key pairing of the oauth_* tables."""

import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import dbstate, mcp_scenarios, semantic, write, write_scenarios  # noqa: E402
from test_dbstate import FakeCatalog, World, k  # noqa: E402

T0, T1 = 1_800_000_000.0, 1_800_000_010.0  # 2027-01-15T08:00:00Z .. +10 s


def mcp_capture(result_text, t0=T0):
    doc = {"jsonrpc": "2.0", "id": 1, "result": {"content": [{"type": "text", "text": result_text}], "isError": False}}
    return {"status": 200, "headers": [["Content-Type", "application/json"]], "body": json.dumps(doc).encode(),
            "t0": t0, "t1": t0 + 0.2, "request_host": "portal.test", "target": "/mcp"}


class References(unittest.TestCase):
    CAPS = {"create": mcp_capture(json.dumps({"id": 41, "name": "Parity"}))}

    def test_a_reference_descends_into_a_tool_results_json_text(self):
        self.assertEqual(write.reference_value(self.CAPS, "create", "result.content.0.text.id"), 41)
        self.assertIsNone(write.reference_value(self.CAPS, "create", "result.content.0.text.nope"))

    def test_a_whole_string_reference_keeps_its_json_type(self):
        body = {"name": "x", "arguments": {"id": "{step:create:result.content.0.text.id}",
                                           "label": "id {step:create:result.content.0.text.id}"}}
        self.assertEqual(write.resolve_body(body, self.CAPS),
                         {"name": "x", "arguments": {"id": 41, "label": "id 41"}})
        self.assertEqual(write.resolve_body({"id": "{step:create:result.x}"}, self.CAPS), {"id": "missing-reference"})

    def test_step_headers_and_an_issued_bearer_go_last(self):
        step = {"json": {}, "auth": "owner", "headers": {"Accept": semantic.MCP_ACCEPT}, "bearer": "{step:t:access_token}"}
        caps = {"t": {"body": json.dumps({"access_token": "abc"}).encode()}}
        headers = write.headers_for(step, {"owner": {"bearer": "1|x"}}, caps)
        self.assertEqual(headers["Accept"], semantic.MCP_ACCEPT)
        self.assertEqual(headers["Authorization"], "Bearer abc")


class McpResponses(unittest.TestCase):
    def test_now_fields_inside_a_tool_result_are_normalized(self):
        step = {"id": "s", "mcp": True, "random_keys": []}
        scenario = {"steps": [step]}
        left = mcp_capture(json.dumps({"id": 1, "created_at": "2027-01-15T08:00:00.000000Z"}))
        right = mcp_capture(json.dumps({"id": 1, "created_at": "2027-01-15T08:01:40.000000Z"}), t0=T0 + 100)
        windows = {"left": (T0, T1), "right": (T0 + 100, T1 + 100)}
        self.assertEqual(write.response_differences(scenario, {"s": left}, {"s": right}, windows), [])
        # Without the MCP flag the timestamps are only text: the difference stays.
        self.assertTrue(write.response_differences({"steps": [{**step, "mcp": False}]}, {"s": left}, {"s": right}, windows))

    def test_a_text_that_is_no_json_stays_a_string(self):
        cap = write.mcp_text_expanded(mcp_capture("Meetup nicht gefunden."))
        self.assertEqual(json.loads(cap["body"])["result"]["content"][0]["text"], "Meetup nicht gefunden.")
        error = {**mcp_capture(""), "body": json.dumps({"jsonrpc": "2.0", "id": 1, "error": {"code": -32601}}).encode()}
        self.assertEqual(write.mcp_text_expanded(error), error)

    def test_a_query_exception_keeps_its_text_but_not_the_clone_or_the_moment(self):
        text = ("Anlegen fehlgeschlagen: SQLSTATE[22P02]: Invalid text representation: 7 ERROR:  invalid input "
                "(Connection: pgsql, Host: 127.0.0.1, Port: 5433, Database: parity_x_w3a, SQL: insert into \"cities\" "
                "(\"latitude\", \"updated_at\", \"population_date\") values (north, 2027-01-15 08:00:04, 2020-01-01 00:00:00))")
        normalized = write.query_exception_normalized(text, (T0, T1))
        self.assertIn("Database: <database>, SQL:", normalized)
        self.assertIn("values (north, <now>, 2020-01-01 00:00:00)", normalized)
        self.assertEqual(write.query_exception_normalized("Stadt nicht gefunden.", (T0, T1)), "Stadt nicht gefunden.")
        left = mcp_capture(text)
        right = mcp_capture(text.replace("w3a", "w3b").replace("08:00:04", "08:01:44"), t0=T0 + 100)
        step = {"id": "s", "mcp": True, "random_keys": []}
        windows = {"left": (T0, T1), "right": (T0 + 100, T1 + 100)}
        self.assertEqual(write.response_differences({"steps": [step]}, {"s": left}, {"s": right}, windows), [])
        other = mcp_capture(text.replace("north", "south"), t0=T0 + 100)
        self.assertTrue(write.response_differences({"steps": [step]}, {"s": left}, {"s": other}, windows))

    def test_a_random_target_masks_only_issued_ids(self):
        uuid_a, uuid_b = "01a23ce4-db9e-724b-b000-262ba956acfa", "01a23ce5-0000-724b-b000-262ba956acfa"
        left = {**mcp_capture("x"), "target": f"/oauth/authorize?client_id={uuid_a}&scope=mcp:use"}
        right = {**mcp_capture("x"), "target": f"/oauth/authorize?client_id={uuid_b}&scope=mcp:use"}
        windows = {"left": (T0, T1), "right": (T0, T1)}
        step = {"id": "s", "random_keys": [], "random_target": True}
        self.assertEqual(write.response_differences({"steps": [step]}, {"s": left}, {"s": right}, windows), [])
        strict = {**step, "random_target": False}
        self.assertEqual([d["part"] for d in write.response_differences({"steps": [strict]}, {"s": left},
                                                                          {"s": right}, windows)], ["target"])

    def test_random_headers_compare_presence_not_value(self):
        cap = {"headers": [["MCP-Session-Id", "abc"], ["Content-Type", "application/json"]]}
        self.assertEqual(write.with_random_headers(cap, ["mcp-session-id"])["headers"],
                         [["MCP-Session-Id", "<random:mcp-session-id>"], ["Content-Type", "application/json"]])
        self.assertIs(write.with_random_headers(cap, None), cap)


class OAuthOutcomes(unittest.TestCase):
    def test_the_code_of_a_redirect_is_masked_and_nothing_else(self):
        self.assertEqual(semantic.masked_code("http://localhost:6274/cb?code=def5&state=parity-state"),
                         "http://localhost:6274/cb?code=%3Ccode%3E&state=parity-state")
        self.assertEqual(semantic.masked_code("http://localhost:6274/cb?error=access_denied&state=s"),
                         "http://localhost:6274/cb?error=access_denied&state=s")
        self.assertIsNone(semantic.masked_code(None))

    def test_tokens_are_masked_and_the_lifetime_rounds_to_minutes(self):
        self.assertEqual(semantic.masked_tokens({"token_type": "Bearer", "expires_in": 28799, "access_token": "eyJ",
                                                 "refresh_token": "def"}),
                         {"token_type": "Bearer", "expires_in": "480 min", "access_token": "<token>",
                          "refresh_token": "<token>"})
        self.assertEqual(semantic.masked_tokens({"error": "invalid_grant"}), {"error": "invalid_grant"})

    def test_the_consent_page_tokens_come_from_the_blade_form_or_the_inertia_props(self):
        old = semantic.SideDriver("old", 1, {"id": "x", "steps": []}, {"login": {}, "scenarios": {}}, "t")
        html = ('<input type="hidden" name="_token" value="csrf1" autocomplete="off">'
                '<input type="hidden" name="auth_token" value="auth1">')
        self.assertEqual(old.consent_tokens(html), ("csrf1", "auth1"))
        new = semantic.SideDriver("new", 1, {"id": "x", "steps": []}, {"login": {}, "scenarios": {}}, "t")
        page = json.dumps({"component": "Auth/OAuthAuthorize", "props": {"csrfToken": "c2", "authToken": "a2"}})
        markup = '<div id="app" data-page="' + page.replace('"', "&quot;") + '"></div>'
        self.assertEqual(new.consent_tokens(markup), ("c2", "a2"))

    def test_the_consent_view_compares_name_scopes_and_an_email_digest_never_the_address(self):
        old = semantic.SideDriver("old", 1, {"id": "x", "steps": []}, {"login": {}, "scenarios": {}}, "t")
        html = ('<title>Authorize Application - Portal</title><h3 class="text-lg">\n  Authorize Parity &amp; Co\n</h3>'
                '<p class="text-sm">Logged in as:</p>\n<p class="font-medium">a@example.org</p>'
                '<li class="flex items-start gap-2"><svg></svg><span class="x">\n MCP nutzen \n</span></li>')
        view = old.consent_view(html)
        self.assertEqual(view["client"], "Parity & Co")
        self.assertEqual(view["scopes"], ["MCP nutzen"])
        self.assertTrue(view["email_is_address"])
        self.assertNotIn("a@example.org", json.dumps(view))
        new = semantic.SideDriver("new", 1, {"id": "x", "steps": []}, {"login": {}, "scenarios": {}}, "t")
        page = json.dumps({"component": "Auth/OAuthAuthorize", "props": {
            "client": {"name": "Parity & Co"}, "userEmail": "a@example.org", "scopes": [{"description": "MCP nutzen"}]}})
        self.assertEqual(new.consent_view('<div id="app" data-page="' + page.replace('"', "&quot;") + '"></div>'), view)
        cipher = json.dumps({"component": "Auth/OAuthAuthorize", "props": {
            "client": {"name": "Parity & Co"}, "userEmail": "brng:Zm9vYmFy", "scopes": [{"description": "MCP nutzen"}]}})
        shown = new.consent_view('<div id="app" data-page="' + cipher.replace('"', "&quot;") + '"></div>')
        self.assertFalse(shown["email_is_address"])
        self.assertNotEqual(shown, view)

    def test_an_old_token_step_without_seeded_tokens_is_a_harness_error(self):
        new = semantic.SideDriver("new", 1, {"id": "x", "steps": []}, {"login": {}, "scenarios": {}}, "t")
        with self.assertRaises(semantic.HarnessError):
            new.run({"id": "use", "kind": "oauth-old-token", "mcp": {}}, {})


class OAuthRows(unittest.TestCase):
    def setUp(self):
        FakeCatalog.columns = {**FakeCatalog.columns,
                               "oauth_access_tokens": {"id": "character varying", "revoked": "boolean",
                                                       "client_id": "uuid",
                                                       "expires_at": "timestamp without time zone"}}
        FakeCatalog.primary_keys = {**FakeCatalog.primary_keys, "oauth_access_tokens": ["id"]}

    def token(self, i, revoked, expires):
        return {"id": i, "revoked": revoked, "client_id": "11111111-1111-4111-8111-11111111111" + i[0], "expires_at": expires}

    def test_random_keys_pair_by_content_and_are_no_id_allocation(self):
        w = World({"oauth_access_tokens": {}})
        a, b, c, d = ("a" * 80, "b" * 80, "c" * 80, "d" * 80)
        # Left inserted a (revoked) and b (live); right the same rows under keys that sort the other way round.
        w.data["left"]["oauth_access_tokens"] = {k(a): self.token(a, True, "2027-01-15T16:00:03"),
                                                 k(b): self.token(b, False, "2027-01-15T16:00:05")}
        w.data["right"]["oauth_access_tokens"] = {k(d): self.token(d, True, "2027-01-15T16:01:43"),
                                                  k(c): self.token(c, False, "2027-01-15T16:01:45")}
        diffs, facts = w.compare()
        self.assertEqual(diffs, [])
        self.assertEqual(facts["inserted"]["oauth_access_tokens"], [2, 2])

    def test_a_key_of_another_shape_is_still_an_id_allocation(self):
        w = World({"oauth_access_tokens": {}})
        w.data["left"]["oauth_access_tokens"] = {k("a" * 80): self.token("a" * 80, False, "2027-01-15T16:00:03")}
        w.data["right"]["oauth_access_tokens"] = {k("short"): self.token("short", False, "2027-01-15T16:01:43")}
        diffs, _ = w.compare()
        self.assertEqual([d["kind"] for d in diffs], ["id-allocation"])

    def test_expiry_counts_from_the_window_and_stays_strict_outside_it(self):
        n = dbstate.Normalizer(FakeCatalog, "oauth_access_tokens", (T0, T1))
        self.assertEqual(n.row({"expires_at": "2027-01-15T16:00:05"})["expires_at"], f"<now+{8 * 3600}s>")
        self.assertEqual(n.row({"expires_at": "2027-01-15T17:00:05"})["expires_at"], "2027-01-15T17:00:05")


class Scenarios(unittest.TestCase):
    CTX = {"meetup": 2, "owner": 1, "meetup_slug": "m", "stranger": 4, "revoker": 5, "candidate": 6, "event": 9,
           "closed_event": None, "country": 1, "city": 3, "lecturer": 1, "course": 1, "subscription": 2,
           "first_token_id": 10, "meetup_name": "M", "city_name": "C", "lecturer_name": "L", "course_name": "K"}

    def test_every_tool_has_a_scenario_with_at_least_six_calls(self):
        with open(os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(
                os.path.abspath(__file__))))), "src", "mcp", "tools.json")) as fh:
            doc = json.load(fh)
        tools = [t["name"] for t in (doc if isinstance(doc, list) else doc["tools"])]
        by_id = {s["id"]: s for s in mcp_scenarios.scenarios(self.CTX)}
        for tool in tools:
            scenario = by_id.get(f"mcp-oauth:tool-{tool.removesuffix('-tool')}")
            self.assertIsNotNone(scenario, tool)
            calls = [st for st in scenario["steps"] if (st.get("json") or {}).get("params", {}).get("name") == tool]
            self.assertGreaterEqual(len(calls), 6, tool)

    def test_mcp_steps_are_flagged_and_oauth_steps_are_semantic(self):
        for s in write_scenarios.scenarios(self.CTX):
            if s["domain"] != "mcp-oauth":
                continue
            for st in s["steps"]:
                if st["path"] == "/mcp" and st["method"] == "POST":
                    self.assertTrue(st.get("mcp"), (s["id"], st["id"]))
                if st.get("kind") in ("oauth", "transient", "oauth-old-token"):
                    self.assertTrue(semantic.is_semantic(st))

    def test_the_old_token_scenario_is_seeded_and_needs_the_token_and_mcp_routes(self):
        scenario = {s["id"]: s for s in mcp_scenarios.scenarios(self.CTX)}["mcp-oauth:oauth-old-token"]
        self.assertEqual(scenario["old_issued_token"]["as"], "owner")
        self.assertEqual(write_scenarios.step_requests(scenario), [("POST", "/mcp"), ("POST", "/oauth/token")])


if __name__ == "__main__":
    unittest.main()
