"""Test keys for the login drivers: secp256k1 ECDSA (LNURL-auth), BIP340 Schnorr (Nostr), bech32 (npub).

Pure Python, no dependency. Slow (a signature takes milliseconds), which does not matter for a handful of logins
per scenario. NEVER use for real keys: no constant time, no side-channel care. The keys are derived from fixed
labels, so both sides of a run (and every run) sign with the same identities.

References: SEC 1 (ECDSA), RFC 6979 (deterministic nonce), BIP340 (Schnorr), BIP173 (bech32), NIP-01 (event id),
LUD-04 (LNURL-auth: the wallet signs k1 itself, no further hashing).
"""

from __future__ import annotations

import hashlib
import hmac
import json

P = 2**256 - 2**32 - 977
N = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141
G = (0x79BE667EF9DCBBAC55A06295CE870B07029BFCDB2DCE28D959F2815B16F81798,
     0x483ADA7726A3C4655DA4FBFC0E1108A8FD17B448A68554199C47D08FFB10D4B8)


def _add(a, b):
    if a is None:
        return b
    if b is None:
        return a
    if a[0] == b[0] and (a[1] + b[1]) % P == 0:
        return None
    if a == b:
        lam = 3 * a[0] * a[0] * pow(2 * a[1], -1, P) % P
    else:
        lam = (b[1] - a[1]) * pow(b[0] - a[0], -1, P) % P
    x = (lam * lam - a[0] - b[0]) % P
    return x, (lam * (a[0] - x) - a[1]) % P


def point_mul(k, point=G):
    result, addend = None, point
    while k:
        if k & 1:
            result = _add(result, addend)
        addend = _add(addend, addend)
        k >>= 1
    return result


def secret_from_label(label: str) -> int:
    """A fixed test secret for a label (sha256, reduced into [1, N-1])."""
    return int.from_bytes(hashlib.sha256(b"parity-test-key:" + label.encode()).digest(), "big") % (N - 1) + 1


def compressed_pubkey(secret: int) -> str:
    x, y = point_mul(secret)
    return ("03" if y & 1 else "02") + x.to_bytes(32, "big").hex()


def xonly_pubkey(secret: int) -> str:
    return point_mul(secret)[0].to_bytes(32, "big").hex()


# --- ECDSA (LNURL-auth) ----------------------------------------------------------

def _rfc6979_nonce(secret: int, z: bytes) -> int:
    x = secret.to_bytes(32, "big")
    h = (int.from_bytes(z, "big") % N).to_bytes(32, "big")
    v, k = b"\x01" * 32, b"\x00" * 32
    k = hmac.new(k, v + b"\x00" + x + h, hashlib.sha256).digest()
    v = hmac.new(k, v, hashlib.sha256).digest()
    k = hmac.new(k, v + b"\x01" + x + h, hashlib.sha256).digest()
    v = hmac.new(k, v, hashlib.sha256).digest()
    while True:
        v = hmac.new(k, v, hashlib.sha256).digest()
        candidate = int.from_bytes(v, "big")
        if 1 <= candidate < N:
            return candidate
        k = hmac.new(k, v + b"\x00", hashlib.sha256).digest()
        v = hmac.new(k, v, hashlib.sha256).digest()


def _der_int(value: int) -> bytes:
    raw = value.to_bytes((value.bit_length() + 7) // 8 or 1, "big")
    if raw[0] & 0x80:
        raw = b"\x00" + raw
    return b"\x02" + bytes([len(raw)]) + raw


def ecdsa_sign_der(secret: int, digest32: bytes) -> str:
    """DER signature (hex, low-s) over a 32-byte digest used as is (LUD-04 signs k1 directly)."""
    if len(digest32) != 32:
        raise ValueError("ECDSA digest must be 32 bytes")
    z = int.from_bytes(digest32, "big")
    k = _rfc6979_nonce(secret, digest32)
    r = point_mul(k)[0] % N
    s = pow(k, -1, N) * (z + r * secret) % N
    if s > N // 2:
        s = N - s
    body = _der_int(r) + _der_int(s)
    return (b"\x30" + bytes([len(body)]) + body).hex()


def ecdsa_verify_der(pubkey_hex: str, digest32: bytes, sig_hex: str) -> bool:
    sig = bytes.fromhex(sig_hex)
    rlen = sig[3]
    r = int.from_bytes(sig[4:4 + rlen], "big")
    s = int.from_bytes(sig[6 + rlen:], "big")
    pub = bytes.fromhex(pubkey_hex)
    x = int.from_bytes(pub[1:], "big")
    y = pow((pow(x, 3, P) + 7) % P, (P + 1) // 4, P)
    if y & 1 != pub[0] & 1:
        y = P - y
    w = pow(s, -1, N)
    point = _add(point_mul(int.from_bytes(digest32, "big") * w % N), point_mul(r * w % N, (x, y)))
    return point is not None and point[0] % N == r


# --- BIP340 Schnorr (Nostr) --------------------------------------------------------

def _tagged(tag: str, data: bytes) -> bytes:
    t = hashlib.sha256(tag.encode()).digest()
    return hashlib.sha256(t + t + data).digest()


def schnorr_sign(secret: int, msg32: bytes, aux: bytes = bytes(32)) -> str:
    px, py = point_mul(secret)
    d = secret if py % 2 == 0 else N - secret
    t = (d ^ int.from_bytes(_tagged("BIP0340/aux", aux), "big")).to_bytes(32, "big")
    pxb = px.to_bytes(32, "big")
    k0 = int.from_bytes(_tagged("BIP0340/nonce", t + pxb + msg32), "big") % N
    if k0 == 0:
        raise ValueError("schnorr nonce is zero")
    rx, ry = point_mul(k0)
    k = k0 if ry % 2 == 0 else N - k0
    rxb = rx.to_bytes(32, "big")
    e = int.from_bytes(_tagged("BIP0340/challenge", rxb + pxb + msg32), "big") % N
    return (rxb + ((k + e * d) % N).to_bytes(32, "big")).hex()


def nostr_event(secret: int, kind: int, tags: list, content: str, created_at: int) -> dict:
    """A signed NIP-01 event."""
    pubkey = xonly_pubkey(secret)
    serialized = json.dumps([0, pubkey, created_at, kind, tags, content], separators=(",", ":"), ensure_ascii=False)
    event_id = hashlib.sha256(serialized.encode()).hexdigest()
    return {"id": event_id, "pubkey": pubkey, "created_at": created_at, "kind": kind, "tags": tags, "content": content,
            "sig": schnorr_sign(secret, bytes.fromhex(event_id))}


# --- bech32 (npub) -------------------------------------------------------------------

_CHARSET = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"


def _polymod(values):
    gen = (0x3B6A57B2, 0x26508E6D, 0x1EA119FA, 0x3D4233DD, 0x2A1462B3)
    chk = 1
    for v in values:
        top = chk >> 25
        chk = (chk & 0x1FFFFFF) << 5 ^ v
        for i in range(5):
            chk ^= gen[i] if (top >> i) & 1 else 0
    return chk


def bech32_encode(hrp: str, data: bytes) -> str:
    acc, bits, five = 0, 0, []
    for byte in data:
        acc = (acc << 8) | byte
        bits += 8
        while bits >= 5:
            bits -= 5
            five.append((acc >> bits) & 31)
    if bits:
        five.append((acc << (5 - bits)) & 31)
    expanded = [ord(c) >> 5 for c in hrp] + [0] + [ord(c) & 31 for c in hrp]
    mod = _polymod(expanded + five + [0] * 6) ^ 1
    checksum = [(mod >> 5 * (5 - i)) & 31 for i in range(6)]
    return hrp + "1" + "".join(_CHARSET[d] for d in five + checksum)


def npub(secret: int) -> str:
    return bech32_encode("npub", bytes.fromhex(xonly_pubkey(secret)))
