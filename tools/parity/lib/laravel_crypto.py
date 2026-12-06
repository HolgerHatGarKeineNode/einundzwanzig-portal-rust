"""Laravel's Encrypter (AES-256-CBC) and the session-payload edit the harness needs for its fixtures.

OLD (laravel/framework v13, src/Illuminate/Encryption/Encrypter.php) encrypts as:
  $iv = random_bytes(16); $value = openssl_encrypt($value, 'aes-256-cbc', $key, 0, $iv)  (base64, PKCS#7)
  $mac = hash_hmac('sha256', base64_encode($iv).$value, $key)
  base64_encode(json_encode(['iv' => base64_encode($iv), 'value' => $value, 'mac' => $mac, 'tag' => '']))
OLD config/app.php: 'cipher' => 'AES-256-CBC'; the key is APP_KEY with its 'base64:' prefix decoded.
The `encrypted` Eloquent cast (WebhookSubscription::secret) stores Crypt::encryptString($value), i.e.
without PHP serialization.

The key is passed in by the caller (APP_KEY from .work/parity.env, read at run time) and never printed.
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import json
import os
import re

from cryptography.hazmat.primitives import padding
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

# The shape of a stored Laravel ciphertext: base64 of {"iv":...,"value":...,"mac":...,"tag":...}.
ENCRYPTED_SHAPE = re.compile(r"^eyJpdiI6[A-Za-z0-9+/=]+$")


def key_bytes(app_key: str) -> bytes:
    if app_key.startswith("base64:"):
        return base64.b64decode(app_key[len("base64:"):])
    return app_key.encode()


def encrypt_string(plaintext: str, app_key: str, iv: bytes | None = None) -> str:
    key = key_bytes(app_key)
    if len(key) != 32:
        raise ValueError("AES-256-CBC needs a 32-byte APP_KEY")
    iv = iv if iv is not None else os.urandom(16)
    padder = padding.PKCS7(128).padder()
    data = padder.update(plaintext.encode()) + padder.finalize()
    encryptor = Cipher(algorithms.AES(key), modes.CBC(iv)).encryptor()
    value = base64.b64encode(encryptor.update(data) + encryptor.finalize()).decode()
    iv_b64 = base64.b64encode(iv).decode()
    mac = hmac.new(key, (iv_b64 + value).encode(), hashlib.sha256).hexdigest()
    payload = json.dumps({"iv": iv_b64, "value": value, "mac": mac, "tag": ""}, separators=(",", ":"))
    return base64.b64encode(payload.encode()).decode()


def decrypt_string(ciphertext: str, app_key: str) -> str:
    key = key_bytes(app_key)
    payload = json.loads(base64.b64decode(ciphertext))
    mac = hmac.new(key, (payload["iv"] + payload["value"]).encode(), hashlib.sha256).hexdigest()
    if not hmac.compare_digest(mac, payload["mac"]):
        raise ValueError("MAC is invalid")
    decryptor = Cipher(algorithms.AES(key), modes.CBC(base64.b64decode(payload["iv"]))).decryptor()
    data = decryptor.update(base64.b64decode(payload["value"])) + decryptor.finalize()
    unpadder = padding.PKCS7(128).unpadder()
    return (unpadder.update(data) + unpadder.finalize()).decode()


def php_serialize_str(value: str) -> str:
    return f's:{len(value.encode())}:"{value}";'


def add_to_session_payload(payload_b64: str, entries: dict) -> str:
    """Add top-level string => int|string entries to a database session payload.

    Laravel's DatabaseSessionHandler stores base64_encode(serialize($attributes)) (SESSION_ENCRYPT=false,
    OLD config/session.php 'encrypt' => env('SESSION_ENCRYPT', false)); $attributes is a flat PHP array
    `a:N:{...}`. The entries are appended and N is raised; an existing key is refused, not overwritten."""
    raw = base64.b64decode(payload_b64).decode()
    head = re.match(r"^a:(\d+):\{", raw)
    if not head or not raw.endswith("}"):
        raise ValueError("session payload is not a serialized PHP array")
    body = raw[head.end():-1]
    added = []
    for key, value in entries.items():
        if php_serialize_str(key) in body:
            raise ValueError(f"session already holds {key}")
        added.append(php_serialize_str(key) + (f"i:{value};" if isinstance(value, int) else php_serialize_str(str(value))))
    out = f"a:{int(head.group(1)) + len(entries)}:{{" + body + "".join(added) + "}"
    return base64.b64encode(out.encode()).decode()


def session_login_key(guard: str = "web") -> str:
    """SessionGuard::getName(): 'login_'.$this->name.'_'.sha1(static::class)."""
    return f"login_{guard}_" + hashlib.sha1(b"Illuminate\\Auth\\SessionGuard").hexdigest()
