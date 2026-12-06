"""Browser-like session driver: a cookie jar over the harness client, Livewire 4 update calls on OLD, Inertia
pages and form posts on NEW, and the two login flows (NIP-07 Nostr, LNURL-auth) signed with test keys.

OLD protocol facts this module relies on (Laravel 13 / Livewire 4, read 2026-12-02):
  - a full page carries `<script ... data-csrf="<token>" data-update-uri="<uri>">` and one
    `wire:snapshot="<html-escaped JSON>"` attribute per component; snapshot.memo.name is the component name
  - POST <update uri> with X-Livewire, JSON {"_token", "components": [{"snapshot", "updates", "calls"}]};
    an event goes as call {"method": "__dispatch", "params": [event name, {named params}]}
  - OLD login (resources/views/livewire/auth/login.blade.php): mount() puts `nostrChallenge` (Locked) and `k1`
    into the snapshot and the session; `#[On('nostrLoggedIn')] loginListener($signedEvent)` checks a kind 22242
    event whose `challenge` tag is the session challenge; LnurlAuthController::callback verifies
    `eza\\lnurl\\auth(k1, sig, key)` (DER signature over the k1 bytes, compressed key) and stores a LoginKey;
    GET /auth/complete-lightning/{k1} logs the session in when the k1 is the session's.

NEW protocol: described per app in write-new-mapping.json ("login" section, see README), because NEW's routes
are the implementer's. Inertia v3 puts the page object either in a `data-page` attribute or in a
`<script data-page="app" type="application/json">` element; both are read.
"""

from __future__ import annotations

import html as html_mod
import json
import re
import time
import urllib.parse
from http.cookies import SimpleCookie

from . import secp256k1
from .client import HOST_HEADER, send
from .errors import HarnessError

LIVEWIRE_SCRIPT = re.compile(r"<script\b[^>]*\bdata-csrf=\"([^\"]*)\"[^>]*\bdata-update-uri=\"([^\"]*)\"", re.S)
LIVEWIRE_SCRIPT_REVERSED = re.compile(r"<script\b[^>]*\bdata-update-uri=\"([^\"]*)\"[^>]*\bdata-csrf=\"([^\"]*)\"", re.S)
SNAPSHOT_ATTR = re.compile(r"wire:snapshot=\"([^\"]*)\"")
INERTIA_ATTR = re.compile(r"\bdata-page=\"([^\"]*)\"")
INERTIA_SCRIPT = re.compile(r"<script\b[^>]*\bdata-page=\"[^\"]*\"[^>]*>(.*?)</script>", re.S)
NOSTR_LOGIN_KIND = 22242


class Session:
    """One client: cookies follow every response, requests come from one source address."""

    def __init__(self, port, ip, label):
        self.port, self.ip, self.label = port, ip, label
        self.cookies = {}
        self.exchanges = []

    def cookie_header(self):
        return "; ".join(f"{k}={v}" for k, v in sorted(self.cookies.items()))

    def absorb(self, headers):
        for name, value in headers:
            if name.lower() != "set-cookie":
                continue
            jar = SimpleCookie()
            jar.load(value)
            for key, morsel in jar.items():
                expired = morsel["max-age"] in ("0", "-1") or morsel.value in ("", "deleted")
                if expired:
                    self.cookies.pop(key, None)
                else:
                    self.cookies[key] = morsel.value

    def request(self, method, target, headers=None, body=None, step=""):
        hdrs = {"Accept": "text/html, application/json", **(headers or {})}
        if self.cookies:
            hdrs["Cookie"] = self.cookie_header()
        cap = send(self.port, method, target, hdrs, self.ip, f"{self.label}:{step or target}", body)
        cap["target"] = target
        self.absorb(cap["headers"])
        self.exchanges.append({"step": step, "method": method, "target": target, "status": cap["status"]})
        current = header(cap, "X-Inertia-Version")
        if (method == "GET" and cap["status"] == 409 and "X-Inertia" in hdrs and current is not None
                and current != hdrs.get("X-Inertia-Version", "")):
            # Inertia's asset-version check: a browser loaded the HTML document first and so carries the
            # current version. Without built assets the version is "" and the check never fires; with them
            # (public/build/manifest.json) a first visit without a known page would answer 409 here.
            return self.request(method, target, {**(headers or {}), "X-Inertia-Version": current}, body, step)
        return cap

    def xsrf(self):
        token = self.cookies.get("XSRF-TOKEN")
        return urllib.parse.unquote(token) if token else None


def header(cap, name):
    for k, v in cap["headers"]:
        if k.lower() == name.lower():
            return v
    return None


def local_path(location):
    """Path + query of a redirect target (absolute URLs point at portal.test)."""
    if not location:
        return None
    parts = urllib.parse.urlsplit(location)
    return (parts.path or "/") + (f"?{parts.query}" if parts.query else "")


# --- Livewire (OLD) ---------------------------------------------------------------------------------------

def livewire_page(page_html):
    """(csrf token, update uri, [snapshot dicts with their raw JSON string under '_raw'])."""
    m = LIVEWIRE_SCRIPT.search(page_html)
    if m:
        csrf, uri = m.group(1), m.group(2)
    else:
        m = LIVEWIRE_SCRIPT_REVERSED.search(page_html)
        if not m:
            raise HarnessError("no Livewire script tag (data-csrf, data-update-uri) on the page")
        uri, csrf = m.group(1), m.group(2)
    snapshots = []
    for raw in SNAPSHOT_ATTR.findall(page_html):
        text = html_mod.unescape(raw)
        snap = json.loads(text)
        snap["_raw"] = text
        snapshots.append(snap)
    return html_mod.unescape(csrf), html_mod.unescape(uri), snapshots


def component(snapshots, name):
    for snap in snapshots:
        if snap.get("memo", {}).get("name") == name:
            return snap
    raise HarnessError(f"no Livewire component {name!r} on the page (found {[s.get('memo', {}).get('name') for s in snapshots]})")


def snapshot_value(snap, key):
    """A public property from snapshot.data; Livewire 4 keeps scalars as is and wraps others as [value, meta]."""
    value = snap["data"].get(key)
    if isinstance(value, list) and len(value) == 2 and isinstance(value[1], dict) and "s" in value[1]:
        return value[0]
    return value


def livewire_body(csrf, snap, calls, updates=None):
    return json.dumps({"_token": csrf, "components": [{"snapshot": snap["_raw"], "updates": updates or {},
                                                       "calls": calls}]}).encode()


def livewire_post(session, csrf, uri, snap, calls, updates=None, step=""):
    """POST one component's calls to the update endpoint.

    Returns (capture, effects of that component or {}, the component's new snapshot or None)."""
    cap = session.request("POST", local_path(uri), {"X-Livewire": "1", "Content-Type": "application/json",
                                                    "Accept": "application/json"},
                          livewire_body(csrf, snap, calls, updates), step=step)
    effects, new_snap = {}, None
    if cap["status"] == 200:
        try:
            comp = json.loads(cap["body"])["components"][0]
            effects = comp.get("effects", {}) or {}
            new_snap = json.loads(comp["snapshot"])
            new_snap["_raw"] = comp["snapshot"]
        except (ValueError, KeyError, IndexError, TypeError):
            pass
    return cap, effects, new_snap


def livewire_call(session, page_html, name, calls, updates=None, step=""):
    """livewire_post for the named component of a freshly loaded page. Returns (capture, effects)."""
    csrf, uri, snapshots = livewire_page(page_html)
    cap, effects, _snap = livewire_post(session, csrf, uri, component(snapshots, name), calls, updates, step)
    return cap, effects


def dispatch_call(event, params):
    return {"path": "", "method": "__dispatch", "params": [event, params]}


# --- Inertia (NEW) ----------------------------------------------------------------------------------------

def inertia_page(page_html):
    m = INERTIA_SCRIPT.search(page_html)
    if m:
        return json.loads(html_mod.unescape(m.group(1)) if m.group(1).lstrip().startswith("&") else m.group(1))
    m = INERTIA_ATTR.search(page_html)
    if m:
        return json.loads(html_mod.unescape(m.group(1)))
    raise HarnessError("no Inertia page object (data-page) on the page")


def dotted(obj, path):
    for part in path.split("."):
        if isinstance(obj, list):
            obj = obj[int(part)]
        else:
            obj = obj[part]
    return obj


def inertia_submit(session, method, path, body, page=None, step=""):
    headers = {"Content-Type": "application/json", "Accept": "text/html, application/xhtml+xml",
               "X-Requested-With": "XMLHttpRequest", "X-Inertia": "true"}
    if page and page.get("version") is not None:
        headers["X-Inertia-Version"] = str(page["version"])
    token = session.xsrf()
    if token:
        headers["X-XSRF-TOKEN"] = token
    return session.request(method, path, headers, json.dumps(body).encode(), step=step)


# --- login flows ------------------------------------------------------------------------------------------

def nostr_login_event(label, challenge, now=None):
    """The browser login page's event, which names the portal as its NIP-42 relay: NEW requires the tag
    (owner decision A1 2026-12-06), OLD reads only the challenge tag."""
    secret = secp256k1.secret_from_label(label)
    tags = [["relay", f"http://{HOST_HEADER}"], ["challenge", challenge]]
    return secp256k1.nostr_event(secret, NOSTR_LOGIN_KIND, tags, "", int(now or time.time()))


def lnurl_signature(label, k1):
    secret = secp256k1.secret_from_label(label)
    return secp256k1.ecdsa_sign_der(secret, bytes.fromhex(k1)), secp256k1.compressed_pubkey(secret)


def _confirm(session, location, step):
    """Follow the post-login redirect once: a logged-in session gets the page, a guest is sent to /login.
    Only for explicit login steps: OLD's dashboard takes 30-40 s per render on the dump (measured 2026-12-02),
    and a login that only opens a session for a Livewire step does not need it."""
    target = local_path(location)
    if not target:
        return None
    cap = session.request("GET", target, step=step)
    return {"status": cap["status"], "location": local_path(header(cap, "Location"))}


def old_nostr_login(session, label, tamper=False, confirm=True):
    page = session.request("GET", "/login", step="login-page")
    if page["status"] != 200:
        return {"login_page": page["status"], "ok": False}
    snap = component(livewire_page(page["body"].decode())[2], "auth.login")
    event = nostr_login_event(label, snapshot_value(snap, "nostrChallenge"))
    if tamper:
        event["content"] = "tampered"
    cap, effects = livewire_call(session, page["body"].decode(), "auth.login",
                                 [dispatch_call("nostrLoggedIn", {"signedEvent": event})], step="nostr-submit")
    redirect = effects.get("redirect")
    return {"login_page": 200, "submit": cap["status"], "redirect": local_path(redirect),
            "after": _confirm(session, redirect, "after-login") if confirm else None, "ok": bool(redirect)}


def old_lnurl_login(session, label, wallet):
    """wallet: a Session from another source address (the wallet calls the callback, not the browser)."""
    page = session.request("GET", "/login", step="login-page")
    if page["status"] != 200:
        return {"login_page": page["status"], "ok": False}
    k1 = snapshot_value(component(livewire_page(page["body"].decode())[2], "auth.login"), "k1")
    return _lnurl_finish(session, wallet, label, k1, "/api/lnurl-auth-callback", "/auth/complete-lightning/{k1}")


def back_on_login_page(location, login_page):
    """A login answered with a redirect back to the login page did not sign in: a validation error (NEW's
    Inertia form) or a refused completion. Query ignored."""
    target = local_path(location)
    return target is not None and target.split("?", 1)[0] == login_page.split("?", 1)[0]


def _lnurl_finish(session, wallet, label, k1, callback, complete, login_page="/login"):
    sig, key = lnurl_signature(label, k1)
    query = urllib.parse.urlencode({"tag": "login", "k1": k1, "sig": sig, "key": key})
    cb = wallet.request("GET", f"{callback}?{query}", {"Accept": "application/json"}, step="lnurl-callback")
    try:
        cb_status = json.loads(cb["body"]).get("status")
    except (ValueError, AttributeError):
        cb_status = None
    done = session.request("GET", complete.replace("{k1}", k1), step="lnurl-complete")
    location = header(done, "Location")
    if back_on_login_page(location, login_page):
        location = None
    return {"login_page": 200, "callback": cb["status"], "callback_status": cb_status, "complete": done["status"],
            "redirect": local_path(location), "after": _confirm(session, location, "after-login"),
            "ok": cb_status == "OK" and done["status"] in (301, 302, 303) and bool(location)}


def new_nostr_login(session, label, spec, tamper=False, confirm=True):
    """spec: write-new-mapping.json login.nostr = {"page", "challenge" (dotted path into the page object),
    "submit": {"method", "path", "field"}}."""
    page_cap = session.request("GET", spec["page"], step="login-page")
    if page_cap["status"] != 200:
        return {"login_page": page_cap["status"], "ok": False}
    page = inertia_page(page_cap["body"].decode())
    event = nostr_login_event(label, dotted(page, spec["challenge"]))
    if tamper:
        event["content"] = "tampered"
    sub = spec["submit"]
    cap = inertia_submit(session, sub.get("method", "POST"), sub["path"], {sub.get("field", "signed_event"): event},
                         page, step="nostr-submit")
    location = header(cap, "Location") or header(cap, "X-Inertia-Location")
    # A refused login redirects back to the login page; OLD's refusal has no redirect at all.
    if back_on_login_page(location, spec["page"]):
        location = None
    return {"login_page": 200, "submit": cap["status"], "redirect": local_path(location),
            "after": _confirm(session, location, "after-login") if confirm else None,
            "ok": cap["status"] in (302, 303, 409) and bool(location)}


def new_lnurl_login(session, label, wallet, spec):
    """spec: login.lnurl = {"page", "k1" (dotted path into the page object), "callback", "complete"}."""
    page_cap = session.request("GET", spec["page"], step="login-page")
    if page_cap["status"] != 200:
        return {"login_page": page_cap["status"], "ok": False}
    k1 = dotted(inertia_page(page_cap["body"].decode()), spec["k1"])
    return _lnurl_finish(session, wallet, label, k1, spec["callback"], spec["complete"], spec["page"])


def comparable(outcome):
    """What two sides' login outcomes must share: statuses and whether the session ended logged in. The redirect
    targets themselves are compared as paths (both apps send a fresh login to the localized dashboard)."""
    after = outcome.get("after") or {}
    # The submit status differs by protocol (Livewire answers 200 with a redirect effect, an Inertia post a
    # 302/303), so it is recorded but not compared.
    return {k: outcome.get(k) for k in ("login_page", "callback", "callback_status", "complete", "redirect", "ok")
            if k in outcome} | {"after_status": after.get("status"), "after_location": after.get("location")}
