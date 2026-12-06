"""Browser-like session driver: a cookie jar over the harness client, Inertia pages and form posts, and the two
login flows (NIP-07 Nostr, LNURL-auth) signed with test keys.

The login protocol is described in write-new-mapping.json ("login" section, see README). Inertia v3 puts the
page object either in a `data-page` attribute or in a `<script data-page="app" type="application/json">`
element; both are read.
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


# --- Inertia ----------------------------------------------------------------------------------------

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
    """The browser login page's event, which names the portal as its NIP-42 relay: the app requires the tag
    (owner decision A1 2026-12-06)."""
    secret = secp256k1.secret_from_label(label)
    tags = [["relay", f"http://{HOST_HEADER}"], ["challenge", challenge]]
    return secp256k1.nostr_event(secret, NOSTR_LOGIN_KIND, tags, "", int(now or time.time()))


def lnurl_signature(label, k1):
    secret = secp256k1.secret_from_label(label)
    return secp256k1.ecdsa_sign_der(secret, bytes.fromhex(k1)), secp256k1.compressed_pubkey(secret)


def _confirm(session, location, step):
    """Follow the post-login redirect once: a logged-in session gets the page, a guest is sent to /login.
    Only for explicit login steps: a login that only opens a session for a later step does not need it."""
    target = local_path(location)
    if not target:
        return None
    cap = session.request("GET", target, step=step)
    return {"status": cap["status"], "location": local_path(header(cap, "Location"))}


def back_on_login_page(location, login_page):
    """A login answered with a redirect back to the login page did not sign in: a validation error (the Inertia
    form) or a refused completion. Query ignored."""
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
    # A refused login redirects back to the login page.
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
    targets themselves are compared as paths. The submit status is recorded but not compared: a login posted
    with or without the asset version answers 302/303 or Inertia's 409, and the redirect carries the outcome."""
    after = outcome.get("after") or {}
    return {k: outcome.get(k) for k in ("login_page", "callback", "callback_status", "complete", "redirect", "ok")
            if k in outcome} | {"after_status": after.get("status"), "after_location": after.get("location")}
