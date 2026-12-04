"""Local sinks for the two side effects that leave the app: broadcasts and webhook deliveries.

Broadcasts. OLD broadcasts ResourceChanged (ShouldBroadcast, channels `portal` and, for meetup events,
`meetup-events`; app/Events/ResourceChanged.php) through the queue; production publishes to Reverb.
Both stacks speak the Pusher HTTP API to Reverb: OLD through pusher/pusher-php-server
(`POST {base_path}/events`, base_path = /apps/{app_id}, body {"name", "data" (JSON string), "channels"}),
NEW through its `reverb` broadcast connection (laravel-rust 0.1.3 docs/broadcasting.md: "`reverb` |
Publishes events to a Reverb server."). Both sides get BROADCAST_CONNECTION=reverb pointed at this sink,
each side with its own REVERB_APP_ID, so the sink attributes every event to a side by its URL and never by
timing.

Webhooks. ChangeRecorder queues one DeliverWebhookJob per eligible subscription; the job POSTs the
envelope to the subscription URL (OLD app/Jobs/DeliverWebhookJob.php) after SsrfGuard::isPublicUrl()
accepted it: `https` only, and every resolved address must pass FILTER_FLAG_NO_PRIV_RANGE |
FILTER_FLAG_NO_RES_RANGE (OLD app/Support/Webhooks/SsrfGuard.php). So the sink is an HTTPS server on a
TEST-NET-3 address (203.0.113.10, RFC 5737) that the harness adds to the namespace's loopback: PHP 8.5
accepts it as public (measured 2026-12-02: filter_var('203.0.113.10', FILTER_VALIDATE_IP,
FILTER_FLAG_NO_PRIV_RANGE|FILTER_FLAG_NO_RES_RANGE) returns the address), and it exists only inside the
harness namespace. Its certificate comes from a CA generated per run; OLD's queue worker trusts it through
an ini file (curl.cainfo, openssl.cafile) appended with PHP_INI_SCAN_DIR, NEW through SSL_CERT_FILE.
Webhook deliveries carry no side marker, so the runner drains one side at a time and the sink records
the side it is told; a delivery outside a drain window is recorded as unattributed and fails the run.

Nominatim. The meetup forms' city search (OLD 593480a: meetups.create/edit searchCity, chooseCity) asks
OpenStreetMap's Nominatim, which the namespace cannot reach. Both apps read NOMINATIM_URL (OLD
config/services.php `nominatim.url`, NEW src/osm.rs NominatimConfig), so a local stub answers `/search`
with jsonv2 rows derived from the query alone: the same hits for both sides and every run.
"""

from __future__ import annotations

import datetime as dt
import ipaddress
import json
import os
import ssl
import subprocess
import threading
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit

WEBHOOK_SINK_IP = "203.0.113.10"
WEBHOOK_SINK_PORT = 8443
BROADCAST_SINK_PORT = 8021
NOMINATIM_STUB_PORT = 8022
APP_IDS = {"left": "parity-left", "right": "parity-right"}


def add_sink_address():
    """Put the TEST-NET-3 sink address on the namespace's loopback (the netns is ours; never the host's)."""
    out = subprocess.run(["ip", "-o", "addr", "show", "dev", "lo"], capture_output=True, text=True).stdout
    if f" {WEBHOOK_SINK_IP}/" in out:
        return
    proc = subprocess.run(["ip", "addr", "add", f"{WEBHOOK_SINK_IP}/32", "dev", "lo"], capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(f"could not add {WEBHOOK_SINK_IP} to lo: {proc.stderr.strip()}")


def write_tls_files(directory):
    """A throwaway CA and a server certificate for WEBHOOK_SINK_IP. Returns (ca_pem, cert_pem, key_pem) paths."""
    from cryptography import x509
    from cryptography.hazmat.primitives import hashes, serialization
    from cryptography.hazmat.primitives.asymmetric import ec
    from cryptography.x509.oid import ExtendedKeyUsageOID, NameOID

    now = dt.datetime.now(dt.timezone.utc)
    ca_key = ec.generate_private_key(ec.SECP256R1())
    ca_name = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "parity-harness throwaway CA")])
    ca = (x509.CertificateBuilder().subject_name(ca_name).issuer_name(ca_name).public_key(ca_key.public_key())
          .serial_number(x509.random_serial_number()).not_valid_before(now - dt.timedelta(hours=1))
          .not_valid_after(now + dt.timedelta(days=1))
          .add_extension(x509.BasicConstraints(ca=True, path_length=0), critical=True)
          .add_extension(x509.KeyUsage(digital_signature=True, key_cert_sign=True, crl_sign=True, content_commitment=False,
                                       key_encipherment=False, data_encipherment=False, key_agreement=False,
                                       encipher_only=False, decipher_only=False), critical=True)
          .add_extension(x509.SubjectKeyIdentifier.from_public_key(ca_key.public_key()), critical=False)
          .sign(ca_key, hashes.SHA256()))
    key = ec.generate_private_key(ec.SECP256R1())
    cert = (x509.CertificateBuilder()
            .subject_name(x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, WEBHOOK_SINK_IP)]))
            .issuer_name(ca_name).public_key(key.public_key()).serial_number(x509.random_serial_number())
            .not_valid_before(now - dt.timedelta(hours=1)).not_valid_after(now + dt.timedelta(days=1))
            .add_extension(x509.SubjectAlternativeName([x509.IPAddress(ipaddress.ip_address(WEBHOOK_SINK_IP))]), critical=False)
            .add_extension(x509.ExtendedKeyUsage([ExtendedKeyUsageOID.SERVER_AUTH]), critical=False)
            .add_extension(x509.BasicConstraints(ca=False, path_length=None), critical=True)
            .add_extension(x509.AuthorityKeyIdentifier.from_issuer_public_key(ca_key.public_key()), critical=False)
            .sign(ca_key, hashes.SHA256()))
    os.makedirs(directory, mode=0o700, exist_ok=True)
    paths = tuple(os.path.join(directory, n) for n in ("ca.pem", "cert.pem", "key.pem"))
    with open(paths[0], "wb") as fh:
        fh.write(ca.public_bytes(serialization.Encoding.PEM))
    with open(paths[1], "wb") as fh:
        fh.write(cert.public_bytes(serialization.Encoding.PEM))
    with open(os.open(paths[2], os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "wb") as fh:
        fh.write(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8,
                                   serialization.NoEncryption()))
    return paths


def php_ini_dir(directory, ca_pem):
    """A directory with one ini file trusting the throwaway CA; append it with PHP_INI_SCAN_DIR=':<dir>'
    (a leading separator keeps PHP's compiled-in scan directory, php.net ini.list "PHP_INI_SCAN_DIR")."""
    os.makedirs(directory, mode=0o700, exist_ok=True)
    with open(os.path.join(directory, "99-parity-ca.ini"), "w") as fh:
        fh.write(f"curl.cainfo={ca_pem}\nopenssl.cafile={ca_pem}\n")
    return directory


class _Recorder:
    def __init__(self):
        self.lock = threading.Lock()
        self.items = []
        self.side = None

    def add(self, item):
        with self.lock:
            self.items.append(item)

    def take(self):
        with self.lock:
            items, self.items = self.items, []
        return items


class BroadcastSink:
    """Pusher HTTP API (`POST /apps/{app_id}/events` and `/batch_events`); answers 200 `{}`."""

    def __init__(self, port=BROADCAST_SINK_PORT):
        self.port = port
        self.recorder = _Recorder()
        recorder = self.recorder
        sides = {v: k for k, v in APP_IDS.items()}

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):  # noqa: N802
                body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
                parts = urlsplit(self.path).path.strip("/").split("/")
                # {path prefix}/apps/{app_id}/events: REVERB_SERVER_PATH may put a prefix in front.
                at = len(parts) - 3
                side = sides.get(parts[at + 1]) if at >= 0 and parts[at] == "apps" else None
                try:
                    doc = json.loads(body or b"{}")
                except ValueError:
                    doc = {"unparseable": body.decode("utf-8", "replace")}
                batch = doc.get("batch") if parts[-1:] == ["batch_events"] else [doc]
                for event in batch or []:
                    recorder.add({"side": side, "path": "/" + "/".join(parts), "event": event})
                payload = b"{}"
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)

            def log_message(self, *_args):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    def start(self):
        self.thread.start()
        return self

    def stop(self):
        self.server.shutdown()
        self.server.server_close()

    def env(self, side, secret):
        """BROADCAST_CONNECTION=reverb pointed at this sink, for both OLD and NEW (same variable names)."""
        return {"BROADCAST_CONNECTION": "reverb", "REVERB_APP_ID": APP_IDS[side], "REVERB_APP_KEY": "parity-key",
                "REVERB_APP_SECRET": secret, "REVERB_HOST": "127.0.0.1", "REVERB_PORT": str(self.port),
                "REVERB_SCHEME": "http"}


class WebhookSink:
    """HTTPS POST receiver on WEBHOOK_SINK_IP; records path, headers and body under the side it is set to."""

    def __init__(self, cert_pem, key_pem, port=WEBHOOK_SINK_PORT, status=200, host=WEBHOOK_SINK_IP):
        self.port, self.status = port, status
        self.recorder = _Recorder()
        recorder = self.recorder
        sink = self

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):  # noqa: N802
                body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
                recorder.add({"side": recorder.side, "path": self.path,
                              "headers": {k.lower(): v for k, v in self.headers.items()}, "body": body})
                payload = b"ok"
                self.send_response(sink.status)
                self.send_header("Content-Type", "text/plain")
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)

            def log_message(self, *_args):
                pass

        self.server = ThreadingHTTPServer((host, port), Handler)
        self.port = self.server.server_address[1]
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert_pem, key_pem)
        self.server.socket = context.wrap_socket(self.server.socket, server_side=True)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    def url(self, subscription_id):
        return f"https://{WEBHOOK_SINK_IP}:{self.port}/parity-webhook/{subscription_id}"

    def start(self):
        self.thread.start()
        return self

    def stop(self):
        self.server.shutdown()
        self.server.server_close()


def nominatim_rows(query):
    """jsonv2 /search rows for a query: one settlement named like the query, with an osm_id fixed by the query
    (the same query finds the same place again), and one street that the meetup forms filter out (category
    `highway`, not place/boundary)."""
    name = query.strip()
    osm_id = 900_000_000 + zlib.crc32(name.lower().encode()) % 100_000_000
    return [
        {"place_id": osm_id, "osm_type": "relation", "osm_id": osm_id, "lat": "49.6123456", "lon": "8.4123456",
         "category": "boundary", "type": "administrative", "place_rank": 16, "importance": 0.41, "addresstype": "town",
         "name": name, "display_name": f"{name}, Parity-Kreis, Deutschland",
         "address": {"town": name, "country": "Deutschland", "country_code": "de"},
         "extratags": {"wikidata": "Q99999999", "wikipedia": f"de:{name}", "population": "4321"}},
        {"place_id": osm_id + 1, "osm_type": "way", "osm_id": osm_id + 1, "lat": "49.6", "lon": "8.4",
         "category": "highway", "type": "residential", "place_rank": 26, "importance": 0.05, "addresstype": "road",
         "name": f"{name}er Straße", "display_name": f"{name}er Straße, {name}, Deutschland",
         "address": {"road": f"{name}er Straße", "country_code": "de"}, "extratags": {}},
    ]


class NominatimStub:
    """GET /search?q=... answers nominatim_rows(q) as JSON; every other path answers []."""

    def __init__(self, port=NOMINATIM_STUB_PORT):
        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):  # noqa: N802
                url = urlsplit(self.path)
                query = (parse_qs(url.query).get("q") or [""])[0]
                rows = nominatim_rows(query) if url.path.rstrip("/").endswith("/search") and query.strip() else []
                payload = json.dumps(rows).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)

            def log_message(self, *_args):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    def start(self):
        self.thread.start()
        return self

    def stop(self):
        self.server.shutdown()
        self.server.server_close()

    def env(self):
        return {"NOMINATIM_URL": f"http://127.0.0.1:{self.port}", "NOMINATIM_USER_AGENT": "parity-harness"}
