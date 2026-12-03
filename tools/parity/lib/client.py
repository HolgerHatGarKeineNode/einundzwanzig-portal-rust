"""HTTP client side of the harness: one exchange per source address slot."""

from __future__ import annotations

import base64
import http.client
import threading
import time

from .errors import HarnessError
from .mutation_proxy import REQUEST_ID_HEADER

HOST_HEADER = "portal.test"
PREFLIGHT_IP = "127.0.1.1"
REQUEST_TIMEOUT_S = 120  # hang guard only

# Guest throttle keys are per client IP (throttle:60,1 on every API group). Every
# single HTTP exchange takes the next slot, chains included, so no IP carries more
# than REQUESTS_PER_IP requests per run: far below 55/min whatever the pacing.
# Left and right of one exchange share the slot, so throttle headers line up.
REQUESTS_PER_IP = 25
_slot_lock = threading.Lock()
_slot = [0]


def next_source_ip():
    with _slot_lock:
        slot = _slot[0]
        _slot[0] += 1
    if slot >= REQUESTS_PER_IP * 248:
        raise HarnessError("source address pool exhausted; raise the pool or pace the run")
    return f"127.0.0.{2 + slot // REQUESTS_PER_IP}"


def send(port, method, target, headers, src_ip, request_id=None, body=None):
    hdrs = {"Host": HOST_HEADER, **headers}
    if request_id:
        hdrs[REQUEST_ID_HEADER] = request_id
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=REQUEST_TIMEOUT_S, source_address=(src_ip, 0))
    t0 = time.time()
    try:
        conn.request(method, target, body=body, headers=hdrs)
        resp = conn.getresponse()
        body = resp.read()
        t1 = time.time()
        return {"status": resp.status, "headers": [list(h) for h in resp.getheaders()], "body": body, "t0": t0, "t1": t1,
                "request_host": hdrs["Host"]}
    finally:
        conn.close()


def encode_capture(capture):
    return {**capture, "body": base64.b64encode(capture["body"]).decode()}
