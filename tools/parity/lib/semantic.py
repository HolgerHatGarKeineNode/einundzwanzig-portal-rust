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
  {"kind": "visit", "as": <label>, "path": <path>, "referer": <path or None>}
      a plain GET in the label's session (logging it in by Nostr first when it has none), the same request on
      both sides, so it needs no NEW mapping; compared: the status and the redirect path. For GET routes that
      write for a signed-in user (the language switch)
NEW side: write-new-mapping.json (see README "NEW mapping"): `login.<flow>` describes NEW's login protocol,
`scenarios.<scenario id>.<step id>` the NEW request for each Livewire step; null or a missing entry means
NEW has not implemented it yet (the scenario is NOT-IMPLEMENTED, never skipped silently).
"""

from __future__ import annotations

import json
import os

from . import session as session_mod
from .client import HOST_HEADER, next_source_ip
from .errors import HarnessError

MAPPING_FILE = "write-new-mapping.json"
SEMANTIC_KINDS = ("login", "livewire", "sql", "visit")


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
    if kinds & {"visit", "livewire"}:
        flows.add("nostr")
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


def outcome(step, http_status, redirect=None, errors=()):
    """Synthetic capture of a Livewire-style action: 200 done, 422 validation errors, else the HTTP error."""
    status = http_status if http_status >= 400 else (422 if errors else 200)
    path = (redirect or "").split("?", 1)[0]
    return synthetic(step, status, {"ok": status == 200, "redirect": redirect if status == 200 else None,
                                    "redirect_segments": [p for p in path.split("/") if p] if status == 200 else [],
                                    "errors": sorted(errors)})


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


class SideDriver:
    """Runs semantic steps for one side (kind "old" or "new") of one scenario."""

    def __init__(self, kind, port, scenario, mapping, label, db_exec=None):
        self.kind, self.port, self.scenario, self.mapping, self.label = kind, port, scenario, mapping, label
        self.db_exec = db_exec
        self.sessions = {}
        self.pages = {}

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
            return synthetic(step, 200, {"ok": True})
        if step["kind"] == "login":
            out = self.login(step["as"], step["flow"], step.get("tamper", False))
            if not out.get("ok"):
                self.sessions.pop(step["as"], None)
            return synthetic(step, 200 if out.get("ok") else 401, session_mod.comparable(out))
        who = step["as"]
        if who not in self.sessions:
            first = self.login(who, confirm=False)
            if not first.get("ok"):
                raise HarnessError(f"{self.kind}: Nostr login of {who} failed before step {step['id']}: {first}")
        sess = self.sessions[who]
        if step["kind"] == "visit":
            return self.run_visit(step, sess, captures)
        if self.kind == "old":
            return self.run_old_livewire(step, who, sess, captures)
        return self.run_new(step, sess, captures)

    def run_visit(self, step, sess, captures):
        from .write import resolve_path

        headers = {"Referer": f"http://{HOST_HEADER}{step['referer']}"} if step.get("referer") else {}
        cap = sess.request("GET", resolve_path(step["path"], captures), headers, step=step["id"])
        return synthetic(step, cap["status"], {"redirect": session_mod.local_path(session_mod.header(cap, "Location"))})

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
            state = {"csrf": csrf, "uri": uri, "snap": session_mod.component(snapshots, step["component"])}
        calls = [{"path": "", "method": m, "params": [resolve_param(v, captures) for v in p]} for m, p in step["calls"]]
        cap, effects, new_snap = session_mod.livewire_post(sess, state["csrf"], state["uri"], state["snap"], calls,
                                                           step.get("updates"), step=step["id"])
        errors = []
        if new_snap is not None:
            errors = old_error_keys(self.scenario, (new_snap.get("memo") or {}).get("errors") or {})
            self.pages[key] = {**state, "snap": new_snap}
        else:
            self.pages.pop(key, None)
        redirect = session_mod.local_path(effects.get("redirect"))
        if redirect:
            self.pages.pop(key, None)  # the browser leaves the page
        return outcome(step, cap["status"], redirect, errors)

    def run_new(self, step, sess, captures):
        """NEW request from the mapping: {"page": path (optional, GET first for the Inertia version and props),
        "method", "path", "body"}; a redirect back carries validation errors in the next page's props.errors."""
        from .write import resolve_path

        spec = self.mapping["scenarios"][self.scenario["id"]][step["id"]]
        page = None
        if spec.get("page"):
            page_cap = sess.request("GET", resolve_path(spec["page"], captures), step=f"{step['id']}:page")
            if page_cap["status"] != 200:
                return outcome(step, max(page_cap["status"], 400))
            page = session_mod.inertia_page(page_cap["body"].decode())
        body = json.loads(resolve_path(json.dumps(spec.get("body", {})), captures))
        cap = session_mod.inertia_submit(sess, spec.get("method", "POST"), resolve_path(spec["path"], captures),
                                         body, page, step=step["id"])
        location = session_mod.local_path(session_mod.header(cap, "Location"))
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
        if cap["status"] in (302, 303) and redirected_back(location, spec.get("page"), captures):
            location = None
        return outcome(step, cap["status"], location, errors)
