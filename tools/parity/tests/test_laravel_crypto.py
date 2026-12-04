"""Unit tests for the Laravel Encrypter port, the session payload edit, and the side-effect sinks."""

import base64
import http.client
import json
import os
import socket
import ssl
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import laravel_crypto as lc  # noqa: E402
from lib import sinks  # noqa: E402

KEY = "base64:" + base64.b64encode(bytes(range(32))).decode()


class Encrypter(unittest.TestCase):
    def test_roundtrip_and_shape(self):
        ct = lc.encrypt_string("whsec_parity", KEY)
        self.assertRegex(ct, lc.ENCRYPTED_SHAPE)
        self.assertEqual(lc.decrypt_string(ct, KEY), "whsec_parity")
        self.assertEqual(set(json.loads(base64.b64decode(ct))), {"iv", "value", "mac", "tag"})

    def test_known_vector_with_fixed_iv(self):
        # Reference from PHP itself (what Laravel's Encrypter calls), key 00..1f, iv 00*16, 2026-12-02:
        #   openssl_encrypt("abc", "aes-256-cbc", $k, OPENSSL_RAW_DATA, $iv)  -> 0dAAiEIigDkvDiVorahkNg==
        #   hash_hmac("sha256", base64($iv) . $value, $k)                     -> 23eb204e...afd2469a
        ct = lc.encrypt_string("abc", KEY, iv=bytes(16))
        payload = json.loads(base64.b64decode(ct))
        self.assertEqual(payload["iv"], "AAAAAAAAAAAAAAAAAAAAAA==")
        self.assertEqual(payload["value"], "0dAAiEIigDkvDiVorahkNg==")
        self.assertEqual(payload["mac"], "23eb204ea417f9dc5c941101c18c7a83d7663ec500e59339142076d3afd2469a")
        self.assertEqual(payload["tag"], "")

    def test_tampered_value_is_rejected(self):
        payload = json.loads(base64.b64decode(lc.encrypt_string("abc", KEY)))
        payload["value"] = base64.b64encode(b"x" * 16).decode()
        with self.assertRaisesRegex(ValueError, "MAC"):
            lc.decrypt_string(base64.b64encode(json.dumps(payload).encode()).decode(), KEY)

    def test_short_key_refused(self):
        with self.assertRaises(ValueError):
            lc.encrypt_string("abc", "base64:" + base64.b64encode(b"short").decode())


class SessionPayload(unittest.TestCase):
    def test_login_entry_appended_and_count_raised(self):
        raw = 'a:2:{s:6:"_token";s:3:"abc";s:9:"_previous";a:1:{s:3:"url";s:1:"/";}}'
        out = base64.b64decode(lc.add_to_session_payload(base64.b64encode(raw.encode()).decode(),
                                                         {lc.session_login_key(): 4})).decode()
        key = lc.session_login_key()
        self.assertTrue(out.startswith("a:3:{"))
        self.assertTrue(out.endswith(f's:{len(key)}:"{key}";i:4;}}'))
        self.assertEqual(key, "login_web_59ba36addc2b2f9401580f014c7f58ea4e30989d")

    def test_existing_key_refused(self):
        raw = 'a:1:{s:1:"k";i:1;}'
        with self.assertRaises(ValueError):
            lc.add_to_session_payload(base64.b64encode(raw.encode()).decode(), {"k": 2})


class Sinks(unittest.TestCase):
    def test_broadcast_sink_attributes_by_app_id_and_prefix(self):
        sink = sinks.BroadcastSink(port=0).start()
        try:
            for path in ("/apps/parity-left/events", "/reverb/apps/parity-right/events", "/apps/someone/events"):
                conn = http.client.HTTPConnection("127.0.0.1", sink.port, timeout=5)
                conn.request("POST", path + "?auth_key=k", body=json.dumps({"name": "n", "channels": ["portal"], "data": "{}"}))
                self.assertEqual(conn.getresponse().status, 200)
                conn.close()
            sides = [item["side"] for item in sink.recorder.take()]
        finally:
            sink.stop()
        self.assertEqual(sides, ["left", "right", None])

    def test_webhook_sink_serves_tls_with_the_throwaway_ca(self):
        with tempfile.TemporaryDirectory() as tmp, tempfile.TemporaryDirectory() as other:
            ca, cert, key = sinks.write_tls_files(tmp)
            foreign_ca, _, _ = sinks.write_tls_files(other)
            self.assertEqual(oct(os.stat(key).st_mode & 0o777), "0o600")
            sink = sinks.WebhookSink(cert, key, port=0, host="127.0.0.1").start()
            try:
                sink.recorder.side = "left"
                ctx = ssl.create_default_context(cafile=ca)
                ctx.check_hostname = False  # the certificate names 203.0.113.10; the chain is what is checked here
                conn = http.client.HTTPSConnection("127.0.0.1", sink.port, context=ctx, timeout=5)
                conn.request("POST", "/parity-webhook/2", body=b"{}", headers={"X-Portal-Event": "a.b"})
                self.assertEqual(conn.getresponse().status, 200)
                conn.close()
                # A second throwaway CA must not verify this sink: each run's CA is its own trust anchor.
                untrusted = ssl.create_default_context(cafile=foreign_ca)
                untrusted.check_hostname = False
                with self.assertRaises(ssl.SSLError):
                    with socket.create_connection(("127.0.0.1", sink.port), timeout=5) as raw:
                        untrusted.wrap_socket(raw).close()
                items = sink.recorder.take()
            finally:
                sink.stop()
        self.assertEqual([(i["side"], i["path"], i["headers"]["x-portal-event"]) for i in items],
                         [("left", "/parity-webhook/2", "a.b")])

    def test_nominatim_rows_one_settlement_one_street_stable_per_query(self):
        settlement, street = sinks.nominatim_rows(" Parity Kursstadt ")
        self.assertEqual((settlement["category"], street["category"]), ("boundary", "highway"))
        self.assertEqual(settlement["name"], "Parity Kursstadt")
        self.assertEqual(settlement["osm_id"], settlement["place_id"])
        self.assertEqual(street["osm_id"], settlement["osm_id"] + 1)
        # The same place again for the same query in any case: a second search must not create a second city.
        self.assertEqual(sinks.nominatim_rows("parity kursstadt")[0]["osm_id"], settlement["osm_id"])
        self.assertNotEqual(sinks.nominatim_rows("Parity Osmdorf")[0]["osm_id"], settlement["osm_id"])


if __name__ == "__main__":
    unittest.main()
