"""Values a step can only build at send time: Nostr events signed over a challenge, and LNURL wallet answers.

A step that declares `nostr_event` gets the placeholder "{nostr-event}" filled per side, right before the
request goes out:
  {"as": <key label>, "challenge": <string, may hold {step:...} references; optional for semantic steps,
   which then read the challenge from the page>, "content": <event content, default "">,
   "tamper": <bool, default False: the content is changed after signing, so the signature fails>,
   "relay": <bool, default False: a NIP-42 relay tag naming the portal comes first, as the browser login page
   adds it; NEW's POST /login/nostr requires it (owner decision A1 2026-12-06), OLD ignores it>}
In a JSON body (or Livewire params) a value that is exactly "{nostr-event}" becomes the event object; in a
path the placeholder becomes the event's JSON, percent-encoded. The event is a kind 22242 event with the
challenge tag (NIP-42 shape, as both apps' NostrLogin::verifyEvent expect), created now: both apps refuse an
event more than 300 s off their clock, so an event built when the plan is made would go stale in a long run.

The capture keeps the path with the placeholder, not the event: each side signs at its own second, and the
resolved target is compared between the sides.
"""

from __future__ import annotations

import json
import time
import urllib.parse

from . import secp256k1
from .client import HOST_HEADER

PLACEHOLDER = "{nostr-event}"
NOSTR_LOGIN_KIND = 22242
PORTAL_RELAY = f"http://{HOST_HEADER}"
_BECH32 = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"


def nostr_event(label, challenge, content="", tamper=False, now=None, relay=False):
    secret = secp256k1.secret_from_label(label)
    tags = [["relay", PORTAL_RELAY]] * relay + [["challenge", challenge]]
    event = secp256k1.nostr_event(secret, NOSTR_LOGIN_KIND, tags, content, int(now or time.time()))
    if tamper:
        event["content"] = content + " (tampered)"
    return event


def event_for(spec, challenge, now=None):
    return nostr_event(spec["as"], challenge, spec.get("content", ""), spec.get("tamper", False), now,
                       spec.get("relay", False))


def fill_value(value, event):
    """The placeholder replaced inside a JSON value: an exact "{nostr-event}" string becomes the event object."""
    if isinstance(value, dict):
        return {k: fill_value(v, event) for k, v in value.items()}
    if isinstance(value, list):
        return [fill_value(v, event) for v in value]
    if value == PLACEHOLDER:
        return event
    return value


def fill_path(path, event):
    if PLACEHOLDER not in path:
        return path
    return path.replace(PLACEHOLDER, urllib.parse.quote(json.dumps(event, separators=(",", ":")), safe=""))


def bech32_decode(text):
    """Data bytes of a bech32 string (BIP173), checksum verified; the LNURL of a login QR code."""
    text = text.lower()
    hrp, _, data = text.rpartition("1")
    if not hrp or len(data) < 6 or any(c not in _BECH32 for c in data):
        raise ValueError("not a bech32 string")
    values = [_BECH32.index(c) for c in data]
    expanded = [ord(c) >> 5 for c in hrp] + [0] + [ord(c) & 31 for c in hrp]
    if secp256k1._polymod(expanded + values) != 1:
        raise ValueError("bech32 checksum mismatch")
    acc, bits, out = 0, 0, bytearray()
    for v in values[:-6]:
        acc = (acc << 5) | v
        bits += 5
        if bits >= 8:
            bits -= 8
            out.append((acc >> bits) & 0xFF)
    return bytes(out)


def k1_of_lnurl(lnurl):
    """The k1 query parameter of the callback URL an LNURL encodes."""
    url = bech32_decode(lnurl).decode()
    k1 = urllib.parse.parse_qs(urllib.parse.urlsplit(url).query).get("k1")
    if not k1:
        raise ValueError("LNURL without k1")
    return k1[0]


def wallet_query(label, k1):
    """The LNURL-auth callback query a wallet holding the label's key sends for k1."""
    secret = secp256k1.secret_from_label(label)
    sig = secp256k1.ecdsa_sign_der(secret, bytes.fromhex(k1))
    return urllib.parse.urlencode({"tag": "login", "k1": k1, "sig": sig, "key": secp256k1.compressed_pubkey(secret)})
