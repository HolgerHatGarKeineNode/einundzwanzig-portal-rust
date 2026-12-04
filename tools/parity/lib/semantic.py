"""Semantic steps: logins and Livewire actions, compared by outcome instead of by HTTP exchange.

OLD answers a Livewire action with 200 and an effects object, NEW (Inertia) with a redirect and session errors;
the exchanges cannot match byte for byte, the outcome can. A semantic step therefore yields a SYNTHETIC capture
on each side: status = the outcome class (200 done, 422 validation errors, else the HTTP error status) and a JSON
body {"ok", "redirect", "redirect_segments", "errors"} (plus the login fields of session.comparable). The
database diff, side effects and queue lists compare as for every other scenario.

Step shapes (scenario side, i.e. what OLD runs):
  {"kind": "login", "flow": "nostr" | "lnurl", "as": <key label>, "tamper": bool}
      a fresh browser session logs in with the test key of the label (secp256k1.secret_from_label); the
      session is kept under the label for later steps of the same scenario
  {"kind": "sql", "sql": <statement>}
      the harness runs the statement on the side's clone (the same text on both sides); used to grant a
      logged-in fixture user a role the dump's config ties to real keys (board/tag-editor npubs), which no
      test key can sign for
  {"kind": "livewire", "as": <label>, "page": <path>, "component": <name>, "updates": {prop: value},
   "calls": [[method, [params...]], ...]}
      GET the page in the label's session (logging it in by Nostr first when it has none), then POST the
      component's update with the given property updates and calls
  {"kind": "oauth", "as": <label>, "client": <client id or {step:...} reference>, "redirect_uri": <uri>,
   "action": "approve" | "deny" | "device-approve" | "device-deny", "query": {extra authorize parameters},
   "tamper": bool, "exchange": bool, "mcp": {JSON-RPC request}}
      the authorization code flow of an MCP client in the label's session (logging it in by Nostr first): GET
      /oauth/authorize with PKCE S256, the answer posted with the consent page's CSRF and auth token (OLD: the
      Blade form's hidden fields, NEW: the Inertia props csrfToken/authToken; `tamper` posts a wrong auth
      token), and with `exchange` the code traded at /oauth/token, `mcp` sent to /mcp with the access token,
      the refresh token traded, `mcp` sent again with the new token and once more with the revoked one, and
      the used refresh token replayed. Compared: every status, the redirects (code -> <code>), what the consent
      page shows (client name, scope descriptions, a digest of the email and whether it reads as an address),
      the token responses (tokens -> <token>) and the MCP responses; no NEW mapping needed (same requests on
      both sides)
  {"kind": "oauth-old-token", "mcp": {JSON-RPC request}}
      tokens OLD issued before the clones forked (scenario flag "old_issued_token", WriteRun.seed_old_tokens),
      so their rows are in every clone: `mcp` with the access token, the refresh token traded, `mcp` with the
      new and with the old access token, and the refresh replayed; compared like "oauth"
  {"kind": "transient", "as": <label>, "mcp": {JSON-RPC request}}
      Passport's transient token in the label's session: POST /oauth/token/refresh with the XSRF-TOKEN cookie
      as X-XSRF-TOKEN, then `mcp` sent to /mcp with only the laravel_token cookie, once with the same
      X-XSRF-TOKEN, once without a CSRF header and once with a wrong X-CSRF-TOKEN. Compared: the statuses,
      the refresh body, which cookies it set, and the MCP responses
  {"kind": "visit", "as": <label>, "path": <path>, "referer": <path or None>}
      a plain GET in the label's session (logging it in by Nostr first when it has none), the same request on
      both sides, so it needs no NEW mapping; compared: the status and the redirect path. For GET routes that
      write for a signed-in user (the language switch)
  {"kind": "browser", "as": <label or None>, "guest": bool, "method", "path", "form": {field: value},
   "handoff": bool, "nostr_event": {...}}
      a plain request in the label's browser session, the same on both sides (no NEW mapping): None = a fresh
      cookie-less client (a signer app's callback), "guest" = the label's session without a login, else the
      label is signed in by Nostr first. A non-GET goes form-encoded with the XSRF-TOKEN cookie as
      X-XSRF-TOKEN, as a browser form does. Compared: the status and the redirect path; with "handoff" also
      the mobile app's deep link on the page (token -> <token>) and what the token is: its shape and
      the user /api/user answers for it (status, id). "{nostr-event}" in the path is filled at send time
      (lib/signed_steps.py)
Extras of a "livewire" step:
  "guest": true            the label's session is not signed in first (the login and mobile pages)
  "component_data": {...}  of several components with the name, the one whose properties have these values
  "wallet": <label>        before the calls, a wallet holding the label's key answers the page's LNURL-auth
                           challenge (OLD: the snapshot property "wallet_from", default "lnurl"; NEW: the
                           mapping's "wallet_from" path into the page); the callback status is compared
  "nostr_event": {...}     "{nostr-event}" in the params is filled, signed over the snapshot property
                           "challenge_prop" (default nostrChallenge) or the given challenge (NEW: the
                           mapping's "challenge" path into the page)
  "old_html_errors": {key: text}  OLD validation errors under a key that is no component property, which
                           Livewire renders but leaves out of the memo: the key counts when the html has the text
  "follow_dispatch": name  OLD dispatched a browser event whose url the page's script opens; the url is
                           visited and its answer compared as "followed" (NEW: the mapping's "follow" path
                           into the JSON answer of a poll); "handoff": true reads the mobile deep link there
NEW mapping extras: "body_from" (a path into the page whose object the form starts from, as useForm(props)
does; "body" overrides fields), "error_keys" ({NEW key: OLD key} where a Livewire property has another name
than the form field), method GET (an Inertia visit without a body; its page answers later steps that name
no "page"), "keep_redirect": true (a redirect to the page's path with another query is a real redirect, not
the re-render in place), an Inertia 409 with X-Inertia-Location counts as the redirect it hands the browser.
NEW side: write-new-mapping.json (see README "NEW mapping"): `login.<flow>` describes NEW's login protocol,
`scenarios.<scenario id>.<step id>` the NEW request for each Livewire step; null or a missing entry means
NEW has not implemented it yet (the scenario is NOT-IMPLEMENTED, never skipped silently).
"""

from __future__ import annotations

import base64
import hashlib
import html as htmllib
import json
import os
import re
import urllib.parse

from . import session as session_mod
from . import signed_steps
from .client import HOST_HEADER, next_source_ip, send
from .errors import HarnessError

MAPPING_FILE = "write-new-mapping.json"
SEMANTIC_KINDS = ("login", "livewire", "sql", "visit", "oauth", "transient", "oauth-old-token", "browser")
# RFC 7636: 43 to 128 unreserved characters; the same verifier on both sides, so the S256 challenge is the same.
PKCE_VERIFIER = "parity-pkce-verifier-0123456789-abcdefghijklmnopqrstuvwxyz"
PKCE_CHALLENGE = base64.urlsafe_b64encode(hashlib.sha256(PKCE_VERIFIER.encode()).digest()).rstrip(b"=").decode()
OAUTH_STATE = "parity-state"
MCP_ACCEPT = "application/json, text/event-stream"
EMAIL_SHAPE = re.compile(r"[^\s@]+@[^\s@]+\.[^\s@]+")
OLD_HIDDEN = re.compile(r'name="(_token|auth_token)" value="([^"]*)"')
# mcp/authorize.blade.php: the heading, the signed-in email and the scope descriptions the user reads.
OLD_CONSENT_CLIENT = re.compile(r"<h3[^>]*>\s*Authorize\s+(.*?)\s*</h3>", re.S)
OLD_CONSENT_EMAIL = re.compile(r'Logged in as:</p>\s*<p class="font-medium">(.*?)</p>', re.S)
OLD_CONSENT_SCOPES = re.compile(r'<li class="flex items-start gap-2">.*?<span[^>]*>\s*(.*?)\s*</span>', re.S)
# The mobile handoff page's link back into the app (OLD: the Blade button's href, NEW: the Inertia prop deepLink).
DEEP_LINK = re.compile(r"einundzwanzig:(?:\\?/){2}auth\?token=([A-Za-z0-9%|._~-]+)")
TOKEN_SHAPE = re.compile(r"\d+\|[A-Za-z0-9]{40,}")
HEX64 = re.compile(r"[0-9a-f]{64}")
OAUTH_ANSWERS = {"approve": ("POST", "/oauth/authorize"), "deny": ("DELETE", "/oauth/authorize"),
                 "device-approve": ("POST", "/oauth/device/authorize"), "device-deny": ("DELETE", "/oauth/device/authorize")}


def is_semantic(step):
    return step.get("kind") in SEMANTIC_KINDS


def load_mapping(harness_dir):
    path = os.path.join(harness_dir, MAPPING_FILE)
    with open(path) as fh:
        doc = json.load(fh)
    if not isinstance(doc.get("login"), dict) or not isinstance(doc.get("scenarios"), dict):
        raise HarnessError(f"{MAPPING_FILE}: needs objects 'login' and 'scenarios'")
    return doc


def mapping_problems(scenario_list, mapping):
    """Gate: every scenario with a Livewire step has a key in mapping.scenarios (null allowed), no stale keys,
    and a non-null entry names every Livewire step of its scenario."""
    problems = []
    semantic = {s["id"]: s for s in scenario_list if any(st.get("kind") == "livewire" for st in s["steps"])}
    for sid in sorted(set(semantic) - set(mapping["scenarios"])):
        problems.append(f"{MAPPING_FILE}: scenario {sid} has Livewire steps but no key in 'scenarios' (null = not implemented)")
    for sid in sorted(set(mapping["scenarios"]) - set(semantic)):
        problems.append(f"{MAPPING_FILE}: 'scenarios' names {sid}, which is no scenario with Livewire steps")
    for sid, entry in mapping["scenarios"].items():
        if entry is None or sid not in semantic:
            continue
        wanted = {st["id"] for st in semantic[sid]["steps"] if st.get("kind") == "livewire"}
        missing = sorted(wanted - set(entry))
        if missing:
            problems.append(f"{MAPPING_FILE}: scenario {sid} lacks NEW requests for steps {missing}")
    for flow in ("nostr", "lnurl"):
        if flow not in mapping["login"]:
            problems.append(f"{MAPPING_FILE}: 'login' has no key {flow!r} (null = not implemented)")
    return problems


def not_implemented_reason(scenario, mapping):
    """Why NEW cannot run this scenario's semantic steps yet, or None."""
    flows = {st["flow"] for st in scenario["steps"] if st.get("kind") == "login"}
    kinds = {st.get("kind") for st in scenario["steps"]}
    if kinds & {"visit", "livewire", "oauth", "transient"}:
        flows.add("nostr")
    if any(st.get("kind") == "browser" and st.get("as") and not st.get("guest") for st in scenario["steps"]):
        flows.add("nostr")
    if any(st.get("wallet") for st in scenario["steps"]):
        flows.add("lnurl")
    if "livewire" in kinds and mapping["scenarios"].get(scenario["id"]) is None:
        return f"{MAPPING_FILE}: scenarios.{scenario['id']} is null"
    for flow in sorted(flows):
        if mapping["login"].get(flow) is None:
            return f"{MAPPING_FILE}: login.{flow} is null"
    return None


def old_error_keys(scenario, errors):
    """OLD's Livewire error keys; a scenario's declared `old_error_prefix` (a Livewire Form object's property
    path, e.g. "form.") is stripped from the keys that start with it, nowhere else."""
    prefix = scenario.get("old_error_prefix")
    if not prefix:
        return list(errors)
    return [key[len(prefix):] if key.startswith(prefix) else key for key in errors]


def synthetic(step, status, body):
    raw = json.dumps(body, sort_keys=True).encode()
    return {"status": status, "headers": [["Content-Type", "application/json"]], "body": raw,
            "request_host": "portal.test", "target": f"semantic:{step['id']}"}


def masked_code(location):
    """A redirect target with its code parameter -> <code> (random by design), local paths kept as they are."""
    if not location:
        return None
    parts = urllib.parse.urlsplit(location)
    pairs = [(k, "<code>" if k == "code" else v) for k, v in urllib.parse.parse_qsl(parts.query, keep_blank_values=True)]
    return urllib.parse.urlunsplit(parts._replace(query=urllib.parse.urlencode(pairs)))


def masked_tokens(doc):
    """A token response with its tokens -> <token> and expires_in in whole minutes (league answers expiry minus
    time(), which drops a second when the clock ticks in between)."""
    if not isinstance(doc, dict):
        return doc
    out = {k: ("<token>" if k in ("access_token", "refresh_token") and isinstance(v, str) else v) for k, v in doc.items()}
    if isinstance(out.get("expires_in"), int):
        out["expires_in"] = f"{round(out['expires_in'] / 60)} min"
    return out


def outcome(step, http_status, redirect=None, errors=(), extra=None):
    """Synthetic capture of a Livewire-style action: 200 done, 422 validation errors, else the HTTP error.
    extra: further compared fields (a wallet answer, a followed url), only when the step declares them."""
    status = http_status if http_status >= 400 else (422 if errors else 200)
    path = (redirect or "").split("?", 1)[0]
    return synthetic(step, status, {"ok": status == 200, "redirect": redirect if status == 200 else None,
                                    "redirect_segments": [p for p in path.split("/") if p] if status == 200 else [],
                                    "errors": sorted(errors), **(extra or {})})


def k1_from(value):
    """A login page's LNURL-auth k1: the value itself when it is one, else the k1 its LNURL encodes."""
    if isinstance(value, str) and HEX64.fullmatch(value):
        return value
    return signed_steps.k1_of_lnurl(value)


def select_component(snapshots, name, wanted):
    """The named component; with `wanted` ({property: value}) the one whose snapshot has those values."""
    if not wanted:
        return session_mod.component(snapshots, name)
    for snap in snapshots:
        if snap.get("memo", {}).get("name") == name and all(
                session_mod.snapshot_value(snap, k) == v for k, v in wanted.items()):
            return snap
    raise HarnessError(f"no Livewire component {name!r} with {wanted} on the page")


def redirected_back(location, page, captures):
    """Inertia's answer to a form that stays on its page is a redirect back to it, where Livewire re-renders in
    place without one. Only a redirect to the mapped `page` path (query ignored) counts as staying."""
    from .write import resolve_path

    if not location or not page:
        return False
    return location.split("?", 1)[0] == resolve_path(page, captures).split("?", 1)[0]


def resolve_param(value, captures):
    """A string param may reference an earlier step ({step:...}); an all-digit result becomes an int."""
    from .write import resolve_path

    if not isinstance(value, str) or "{step:" not in value:
        return value
    out = resolve_path(value, captures)
    return int(out) if out.isdigit() else out


def authorize_params(client, redirect_uri):
    """GET /oauth/authorize parameters of an MCP client: PKCE S256, scope mcp:use."""
    return {"response_type": "code", "client_id": client, "redirect_uri": redirect_uri, "state": OAUTH_STATE,
            "scope": "mcp:use", "code_challenge": PKCE_CHALLENGE, "code_challenge_method": "S256"}


class SideDriver:
    """Runs semantic steps for one side (kind "old" or "new") of one scenario."""

    def __init__(self, kind, port, scenario, mapping, label, db_exec=None, db_rows=None):
        self.kind, self.port, self.scenario, self.mapping, self.label = kind, port, scenario, mapping, label
        self.db_exec, self.db_rows = db_exec, db_rows
        self.sessions = {}
        self.pages = {}
        # NEW: the last Inertia page each label saw, for steps whose mapping names no page of their own.
        self.new_pages = {}
        # {"client", "access_token", "refresh_token"} OLD issued before the clones forked (WriteRun.seed_old_tokens).
        self.old_tokens = None

    def session(self, who):
        if who not in self.sessions:
            self.sessions[who] = session_mod.Session(self.port, next_source_ip(), f"{self.label}:{who}")
        return self.sessions[who]

    def login(self, who, flow="nostr", tamper=False, confirm=True):
        sess = self.session(who)
        if self.kind == "old":
            if flow == "nostr":
                return session_mod.old_nostr_login(sess, who, tamper, confirm)
            return session_mod.old_lnurl_login(sess, who, session_mod.Session(self.port, next_source_ip(), "wallet"))
        spec = self.mapping["login"][flow]
        if flow == "nostr":
            return session_mod.new_nostr_login(sess, who, spec, tamper, confirm)
        return session_mod.new_lnurl_login(sess, who, session_mod.Session(self.port, next_source_ip(), "wallet"), spec)

    def run(self, step, captures):
        if step["kind"] == "sql":
            self.db_exec(step["sql"])
            if step.get("query"):
                # The same rows on both sides (identical clones), so later steps can name what the sql made.
                return synthetic(step, 200, {"ok": True, "rows": self.db_rows(step["query"])})
            return synthetic(step, 200, {"ok": True})
        if step["kind"] == "browser":
            return self.run_browser(step, captures)
        if step["kind"] == "oauth-old-token":
            return self.run_old_token(step)
        if step["kind"] == "login":
            out = self.login(step["as"], step["flow"], step.get("tamper", False))
            if not out.get("ok"):
                self.sessions.pop(step["as"], None)
            return synthetic(step, 200 if out.get("ok") else 401, session_mod.comparable(out))
        who = step["as"]
        if who not in self.sessions and step.get("guest"):
            self.session(who)
        if who not in self.sessions:
            first = self.login(who, confirm=False)
            if not first.get("ok"):
                raise HarnessError(f"{self.kind}: Nostr login of {who} failed before step {step['id']}: {first}")
        sess = self.sessions[who]
        if step["kind"] == "visit":
            return self.run_visit(step, sess, captures)
        if step["kind"] == "oauth":
            return self.run_oauth(step, sess, captures)
        if step["kind"] == "transient":
            return self.run_transient(step, sess)
        if self.kind == "old":
            return self.run_old_livewire(step, who, sess, captures)
        return self.run_new(step, sess, captures)

    def run_visit(self, step, sess, captures):
        from .write import resolve_path

        headers = {"Referer": f"http://{HOST_HEADER}{step['referer']}"} if step.get("referer") else {}
        cap = sess.request("GET", resolve_path(step["path"], captures), headers, step=step["id"])
        return synthetic(step, cap["status"], {"redirect": session_mod.local_path(session_mod.header(cap, "Location"))})

    def run_browser(self, step, captures):
        from .write import resolve_path

        who = step.get("as")
        if who is None:
            sess = session_mod.Session(self.port, next_source_ip(), f"{self.label}:client:{step['id']}")
        else:
            if who not in self.sessions and step.get("guest"):
                self.session(who)
            if who not in self.sessions and not self.login(who, confirm=False).get("ok"):
                raise HarnessError(f"{self.kind}: Nostr login of {who} failed before step {step['id']}")
            sess = self.sessions[who]
        path = resolve_path(step["path"], captures)
        if step.get("nostr_event"):
            spec = step["nostr_event"]
            path = signed_steps.fill_path(path, signed_steps.event_for(spec, resolve_path(spec["challenge"], captures)))
        headers, body = {}, None
        if step["method"] != "GET":
            headers["Content-Type"] = "application/x-www-form-urlencoded"
            if sess.xsrf():
                headers["X-XSRF-TOKEN"] = sess.xsrf()
            body = urllib.parse.urlencode(step.get("form") or {}).encode()
        cap = sess.request(step["method"], path, headers, body, step=step["id"])
        out = {"redirect": session_mod.local_path(session_mod.header(cap, "Location"))}
        if step.get("handoff"):
            out.update(self.handoff_view(cap, step["id"]))
        return synthetic(step, cap["status"], out)

    def handoff_view(self, cap, sid):
        """The mobile handoff page's deep link (token masked) and what its token is: shape, and the user
        /api/user answers for it. A page without a deep link has deep_link None."""
        text = htmllib.unescape(cap["body"].decode("utf-8", "replace")) if cap["status"] == 200 else ""
        m = DEEP_LINK.search(text)
        if not m:
            return {"deep_link": None}
        token = urllib.parse.unquote(m.group(1))
        user = send(self.port, "GET", "/api/user", {"Accept": "application/json", "Authorization": f"Bearer {token}"},
                    next_source_ip(), f"{self.label}:{sid}:token-user")
        try:
            doc = json.loads(user["body"]) if user["body"] else {}
        except ValueError:
            doc = {}
        uid = (doc.get("data") or doc).get("id") if isinstance(doc, dict) else None
        return {"deep_link": "einundzwanzig://auth?token=<token>", "token_shape": bool(TOKEN_SHAPE.fullmatch(token)),
                "token_user": {"status": user["status"], "id": uid}}

    def follow(self, sess, url, step):
        """The url a page's script opens next, visited in the session: status, redirect, the handoff view."""
        if not url:
            return None
        cap = sess.request("GET", session_mod.local_path(url), step=f"{step['id']}:follow")
        out = {"status": cap["status"], "redirect": session_mod.local_path(session_mod.header(cap, "Location"))}
        if step.get("handoff"):
            out.update(self.handoff_view(cap, step["id"]))
        return out

    def wallet(self, label, k1, step):
        """A wallet (its own client) answers the LNURL-auth challenge k1 with the label's key."""
        if self.kind == "old":
            callback = "/api/lnurl-auth-callback"
        else:
            callback = self.mapping["login"]["lnurl"]["callback"]
        client = session_mod.Session(self.port, next_source_ip(), f"{self.label}:wallet")
        cap = client.request("GET", f"{callback}?{signed_steps.wallet_query(label, k1)}", {"Accept": "application/json"},
                             step=f"{step['id']}:wallet")
        try:
            status = json.loads(cap["body"]).get("status")
        except (ValueError, AttributeError):
            status = None
        return {"status": cap["status"], "callback_status": status}

    def consent_tokens(self, html):
        """(CSRF token, auth token) of the consent page: OLD's Blade form fields, NEW's Inertia props."""
        if self.kind == "old":
            fields = dict(OLD_HIDDEN.findall(html))
            return fields.get("_token"), fields.get("auth_token")
        props = session_mod.inertia_page(html).get("props") or {}
        return props.get("csrfToken"), props.get("authToken")

    def consent_view(self, html):
        """What the consent page shows: the client's name, the signed-in email (as a digest, so no address lands in a
        report, plus whether it reads as an address rather than ciphertext) and the scope descriptions."""
        if self.kind == "old":
            client = OLD_CONSENT_CLIENT.search(html)
            email = OLD_CONSENT_EMAIL.search(html)
            view = {"client": htmllib.unescape(client.group(1)) if client else None,
                    "email": htmllib.unescape(email.group(1).strip()) if email else None,
                    "scopes": [htmllib.unescape(s) for s in OLD_CONSENT_SCOPES.findall(html)]}
        else:
            props = session_mod.inertia_page(html).get("props") or {}
            view = {"client": (props.get("client") or {}).get("name"), "email": props.get("userEmail"),
                    "scopes": [scope.get("description") for scope in props.get("scopes") or []]}
        email = view.pop("email")
        view["email_sha256"] = hashlib.sha256(email.encode()).hexdigest()[:16] if email else None
        view["email_is_address"] = bool(email) and EMAIL_SHAPE.fullmatch(email) is not None
        return view

    def json_post(self, path, body, step, bearer=None, accept="application/json", extra=None):
        headers = {"Accept": accept, "Content-Type": "application/json", **(extra or {})}
        if bearer:
            headers["Authorization"] = f"Bearer {bearer}"
        cap = send(self.port, "POST", path, headers, next_source_ip(), f"{self.label}:{step}", json.dumps(body).encode())
        try:
            doc = json.loads(cap["body"]) if cap["body"] else None
        except ValueError:
            doc = {"unparseable": cap["body"][:200].decode("utf-8", "replace")}
        return cap, doc

    def mcp_call(self, request, token, step, extra=None):
        from .write import mcp_text_expanded

        cap, _ = self.json_post("/mcp", request, step, bearer=token, accept=MCP_ACCEPT, extra=extra)
        cap = mcp_text_expanded(cap)
        try:
            doc = json.loads(cap["body"]) if cap["body"] else None
        except ValueError:
            doc = {"unparseable": cap["body"][:200].decode("utf-8", "replace")}
        return {"status": cap["status"], "body": doc}

    def run_oauth(self, step, sess, captures):
        from .write import resolve_path

        client = resolve_path(step["client"], captures)
        params = {**authorize_params(client, step["redirect_uri"]), **step.get("query", {})}
        page = sess.request("GET", "/oauth/authorize?" + urllib.parse.urlencode(params), step=f"{step['id']}:authorize")
        out = {"authorize": page["status"], "authorize_redirect": masked_code(session_mod.header(page, "Location"))}
        if page["status"] != 200:
            if "json" in (session_mod.header(page, "Content-Type") or ""):
                out["authorize_body"] = json.loads(page["body"] or b"null")
            return synthetic(step, 200, out)
        html = page["body"].decode("utf-8", "replace")
        csrf, auth_token = self.consent_tokens(html)
        out["consent_tokens"] = [bool(csrf), bool(auth_token)]
        out["consent"] = self.consent_view(html)
        method, path = OAUTH_ANSWERS[step["action"]]
        form = {"_token": csrf or "", "state": OAUTH_STATE, "client_id": client,
                "auth_token": "parity-wrong-token" if step.get("tamper") else auth_token or ""}
        if method == "DELETE":
            form["_method"] = "DELETE"
        answer = sess.request("POST", path, {"Content-Type": "application/x-www-form-urlencoded"},
                              urllib.parse.urlencode(form).encode(), step=f"{step['id']}:answer")
        location = session_mod.header(answer, "Location")
        out.update({"answer": answer["status"], "answer_redirect": masked_code(location)})
        code = urllib.parse.parse_qs(urllib.parse.urlsplit(location or "").query).get("code")
        if not code or not step.get("exchange"):
            return synthetic(step, 200, out)
        cap, issued = self.exchange_code(client, step["redirect_uri"], code[0], f"{step['id']}:token")
        out["token"] = {"status": cap["status"], "body": masked_tokens(issued)}
        if cap["status"] == 200:
            out.update(self.use_tokens(step, client, issued["access_token"], issued["refresh_token"]))
        return synthetic(step, 200, out)

    def exchange_code(self, client, redirect_uri, code, sid):
        return self.json_post("/oauth/token", {"grant_type": "authorization_code", "client_id": client,
                                               "redirect_uri": redirect_uri, "code_verifier": PKCE_VERIFIER,
                                               "code": code}, sid)

    def use_tokens(self, step, client, access, refresh):
        """`mcp` with the access token, the refresh token traded, `mcp` with the new and with the old access token
        (revoked by the refresh), and the refresh token replayed (refused)."""
        out = {"mcp": self.mcp_call(step["mcp"], access, f"{step['id']}:mcp")}
        body = {"grant_type": "refresh_token", "client_id": client, "refresh_token": refresh}
        cap, refreshed = self.json_post("/oauth/token", body, f"{step['id']}:refresh")
        out["refresh"] = {"status": cap["status"], "body": masked_tokens(refreshed)}
        if cap["status"] == 200:
            out["mcp_refreshed"] = self.mcp_call(step["mcp"], refreshed["access_token"], f"{step['id']}:mcp-refreshed")
        out["mcp_revoked"] = self.mcp_call(step["mcp"], access, f"{step['id']}:mcp-revoked")
        cap, replayed = self.json_post("/oauth/token", body, f"{step['id']}:refresh-replay")
        out["refresh_replay"] = {"status": cap["status"], "body": masked_tokens(replayed)}
        return out

    def issue_tokens(self, who, client, redirect_uri):
        """The authorization code flow approved and exchanged; returns the token response, or None."""
        sess = self.session(who)
        if not self.login(who, confirm=False).get("ok"):
            return None
        page = sess.request("GET", "/oauth/authorize?" + urllib.parse.urlencode(authorize_params(client, redirect_uri)),
                            step="seed:authorize")
        if page["status"] != 200:
            return None
        csrf, auth_token = self.consent_tokens(page["body"].decode("utf-8", "replace"))
        form = {"_token": csrf or "", "state": OAUTH_STATE, "client_id": client, "auth_token": auth_token or ""}
        answer = sess.request("POST", "/oauth/authorize", {"Content-Type": "application/x-www-form-urlencoded"},
                              urllib.parse.urlencode(form).encode(), step="seed:answer")
        location = session_mod.header(answer, "Location") or ""
        code = urllib.parse.parse_qs(urllib.parse.urlsplit(location).query).get("code")
        if not code:
            return None
        cap, issued = self.exchange_code(client, redirect_uri, code[0], "seed:token")
        return issued if cap["status"] == 200 else None

    def run_old_token(self, step):
        """Tokens OLD issued, used on this side: MCP, refresh, MCP with the new and with the old token, replay."""
        tokens = self.old_tokens
        if not tokens:
            raise HarnessError(f"{self.kind}: step {step['id']} needs tokens OLD issued before the clones forked")
        return synthetic(step, 200, self.use_tokens(step, tokens["client"], tokens["access_token"], tokens["refresh_token"]))

    def run_transient(self, step, sess):
        xsrf = sess.xsrf() or ""
        refresh = sess.request("POST", "/oauth/token/refresh", {"X-XSRF-TOKEN": xsrf}, b"", step=f"{step['id']}:refresh")
        cookies = sorted({c.split("=", 1)[0].strip() for k, c in refresh["headers"] if k.lower() == "set-cookie"})
        out = {"refresh": refresh["status"], "body": refresh["body"].decode("utf-8", "replace") if refresh["status"] == 200
               else None, "cookies": cookies}
        token = sess.cookies.get("laravel_token")
        if not token:
            return synthetic(step, 200, out)
        cookie = {"Cookie": f"laravel_token={token}"}
        for name, extra in (("mcp", {"X-XSRF-TOKEN": xsrf}), ("mcp_without_csrf", {}),
                            ("mcp_wrong_csrf", {"X-CSRF-TOKEN": "parity-wrong-token"})):
            out[name] = self.mcp_call(step["mcp"], None, f"{step['id']}:{name}", {**cookie, **extra})
        return synthetic(step, 200, out)

    def run_old_livewire(self, step, who, sess, captures):
        """Like a browser: the page is loaded once per (user, page) and later actions on the same component post
        the snapshot the previous update returned; "reload": true in a step loads the page again."""
        from .write import resolve_path

        path = resolve_path(step["page"], captures)
        key = (who, path, step["component"])
        state = self.pages.get(key)
        if state is None or step.get("reload"):
            page = sess.request("GET", path, step=f"{step['id']}:page")
            if page["status"] != 200:
                self.pages.pop(key, None)
                return outcome(step, max(page["status"], 400))
            csrf, uri, snapshots = session_mod.livewire_page(page["body"].decode())
            state = {"csrf": csrf, "uri": uri,
                     "snap": select_component(snapshots, step["component"], step.get("component_data"))}
        extra = {}
        if step.get("wallet"):
            k1 = k1_from(session_mod.snapshot_value(state["snap"], step.get("wallet_from", "lnurl")))
            extra["wallet"] = self.wallet(step["wallet"], k1, step)
        calls = [{"path": "", "method": m, "params": [resolve_param(v, captures) for v in p]} for m, p in step["calls"]]
        if step.get("nostr_event"):
            spec = step["nostr_event"]
            challenge = (resolve_path(spec["challenge"], captures) if spec.get("challenge")
                         else session_mod.snapshot_value(state["snap"], spec.get("challenge_prop", "nostrChallenge")))
            calls = signed_steps.fill_value(calls, signed_steps.event_for(spec, challenge))
        # Property paths may name an earlier step's row too ("featured.{step:seed:rows.2.0}"); a path stays a string.
        updates = {resolve_path(k, captures) if "{step:" in k else k: resolve_param(v, captures)
                   for k, v in (step.get("updates") or {}).items()}
        cap, effects, new_snap = session_mod.livewire_post(sess, state["csrf"], state["uri"], state["snap"], calls,
                                                           updates, step=step["id"])
        errors = []
        redirect = session_mod.local_path(effects.get("redirect"))
        if new_snap is not None:
            bag = dict((new_snap.get("memo") or {}).get("errors") or {})
            if redirect:
                # Livewire keeps the error bag across requests until a validate() resets it; a call that went on
                # to redirect threw nothing, so the errors it merely carried over from the request are stale.
                sent = (state["snap"].get("memo") or {}).get("errors") or {}
                bag = {k: v for k, v in bag.items() if sent.get(k) != v}
            errors = old_error_keys(self.scenario, bag)
            self.pages[key] = {**state, "snap": new_snap}
        else:
            self.pages.pop(key, None)
        # Livewire persists only errors named like a component property (SupportValidation::dehydrate); an
        # error under another key ("nostr") is only rendered, so the step names the text that shows it.
        for err_key, needle in (step.get("old_html_errors") or {}).items():
            if err_key not in errors and needle in (effects.get("html") or ""):
                errors.append(err_key)
        if redirect:
            self.pages.pop(key, None)  # the browser leaves the page
        if step.get("follow_dispatch"):
            url = next((d.get("params", {}).get("url") for d in effects.get("dispatches") or []
                        if d.get("name") == step["follow_dispatch"]), None)
            extra["followed"] = self.follow(sess, url, step)
        return outcome(step, cap["status"], redirect, errors, extra)

    def run_new(self, step, sess, captures):
        """NEW request from the mapping: {"page": path (optional, GET first for the Inertia version and props),
        "method", "path", "body"}; a redirect back carries validation errors in the next page's props.errors."""
        from .write import resolve_path

        spec = self.mapping["scenarios"][self.scenario["id"]][step["id"]]
        who = step.get("as")
        page = None
        if spec.get("page"):
            page_cap = sess.request("GET", resolve_path(spec["page"], captures), step=f"{step['id']}:page")
            if page_cap["status"] != 200:
                return outcome(step, max(page_cap["status"], 400))
            page = session_mod.inertia_page(page_cap["body"].decode())
            self.new_pages[who] = page
        known = page or self.new_pages.get(who)
        extra = {}
        if step.get("wallet"):
            extra["wallet"] = self.wallet(step["wallet"], k1_from(session_mod.dotted(known, spec["wallet_from"])), step)
        body = json.loads(resolve_path(json.dumps(spec.get("body", {})), captures))
        if spec.get("body_from"):
            body = {**session_mod.dotted(known, spec["body_from"]), **body}
        if step.get("nostr_event"):
            nspec = step["nostr_event"]
            challenge = (resolve_path(nspec["challenge"], captures) if nspec.get("challenge")
                         else session_mod.dotted(known, spec["challenge"]))
            body = signed_steps.fill_value(body, signed_steps.event_for(nspec, challenge))
        method, path = spec.get("method", "POST"), resolve_path(spec["path"], captures)
        if method == "GET":
            cap = self.inertia_visit(sess, path, known, step)
            if cap["status"] == 200 and not spec.get("follow"):
                try:
                    self.new_pages[who] = json.loads(cap["body"])
                except ValueError:
                    pass
        else:
            cap = session_mod.inertia_submit(sess, method, path, body, page, step=step["id"])
        if spec.get("follow"):
            try:
                url = session_mod.dotted(json.loads(cap["body"]), spec["follow"])
            except (ValueError, KeyError, TypeError):
                url = None
            extra["followed"] = self.follow(sess, url, step)
        location = session_mod.local_path(session_mod.header(cap, "Location"))
        if cap["status"] == 409 and session_mod.header(cap, "X-Inertia-Location"):
            # Inertia's full-page visit (a login hands the browser a fresh document): a redirect for the browser.
            location = session_mod.local_path(session_mod.header(cap, "X-Inertia-Location"))
            cap = {**cap, "status": 302}
        errors = []
        if location and cap["status"] in (302, 303):
            after = {"X-Inertia": "true", "X-Requested-With": "XMLHttpRequest", "Accept": "text/html, application/xhtml+xml"}
            if page and page.get("version") is not None:
                after["X-Inertia-Version"] = str(page["version"])
            nxt = sess.request("GET", location, after, step=f"{step['id']}:after")
            try:
                errors = list((json.loads(nxt["body"]).get("props") or {}).get("errors") or {})
            except (ValueError, AttributeError):
                errors = []
        renames = spec.get("error_keys") or {}
        errors = [renames.get(key, key) for key in errors]
        if cap["status"] in (302, 303) and not spec.get("keep_redirect") and redirected_back(location, spec.get("page"), captures):
            location = None
        return outcome(step, cap["status"], location, errors, extra)

    @staticmethod
    def inertia_visit(sess, path, page, step):
        headers = {"X-Inertia": "true", "X-Requested-With": "XMLHttpRequest", "Accept": "text/html, application/xhtml+xml"}
        if page and page.get("version") is not None:
            headers["X-Inertia-Version"] = str(page["version"])
        return sess.request("GET", path, headers, step=step["id"])
