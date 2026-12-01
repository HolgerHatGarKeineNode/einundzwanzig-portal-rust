"""Mutation proxy for harness calibration (test-strategy section 1.7, step 2).

Sits between the harness and the right-hand app as a real HTTP hop and plants
exactly four differences, each in a different response, first eligible wins:

  location  - one Location header gets a suffix
  decimal   - one numeric string ("12.5") becomes a JSON number (12.5)
  drop      - one array with >= 2 items loses its last item
  field     - one string field of an object gets a suffix

Every planted change is written to a ledger (request id, where, path). The harness
then requires its reported differences to equal the ledger exactly.

The outbound connection binds to the client's source address so per-IP throttle
keys stay the same as on the unproxied side.
"""

from __future__ import annotations

import http.client
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from .diff import DECIMAL_STRING, _key_path

KINDS = ("location", "decimal", "drop", "field")
REQUEST_ID_HEADER = "X-Parity-Request"


def _find(value, path, predicate):
    """Depth-first search; returns (path, parent, key) of the first match."""
    if isinstance(value, dict):
        for key in sorted(value):
            sub = _key_path(path, key)
            if predicate(value[key], parent=value):
                return sub, value, key
            found = _find(value[key], sub, predicate)
            if found:
                return found
    elif isinstance(value, list):
        for i, item in enumerate(value):
            sub = f"{path}[{i}]"
            if predicate(item, parent=value):
                return sub, value, i
            found = _find(item, sub, predicate)
            if found:
                return found
    return None


def plant(kind, status, headers, body):
    """Return (headers, body, where, path) with one mutation applied, or None."""
    if kind == "location":
        for i, (name, value) in enumerate(headers):
            if name.lower() == "location":
                headers = list(headers)
                headers[i] = (name, value + "-parity-mutation")
                return headers, body, "header:location", ""
        return None
    ctype = next((v for n, v in headers if n.lower() == "content-type"), "")
    if "json" not in ctype.lower() or not body:
        return None
    try:
        doc = json.loads(body)
    except ValueError:
        return None
    root_is = {"decimal": lambda v: isinstance(v, str) and DECIMAL_STRING.match(v) is not None,
               "drop": lambda v: isinstance(v, list) and len(v) >= 2,
               "field": lambda v: isinstance(v, str) and v != "" and DECIMAL_STRING.match(v) is None}[kind]
    if kind == "drop" and root_is(doc):
        doc.pop()
        path = "$"
    else:
        if kind == "field":
            found = _find(doc, "$", lambda v, parent: isinstance(parent, dict) and root_is(v))
        else:
            found = _find(doc, "$", lambda v, parent: root_is(v))
        if not found:
            return None
        path, parent, key = found
        if kind == "decimal":
            parent[key] = float(parent[key])
        elif kind == "drop":
            parent[key].pop()
        else:
            parent[key] = parent[key] + "-parity-mutation"
    new_body = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    return headers, new_body, "body", path


class MutationProxy:
    def __init__(self, listen_port, upstream_port, timeout=120):
        self.ledger = []
        self.pending = list(KINDS)
        self.lock = threading.Lock()
        proxy = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *args):
                pass

            def do_GET(self):
                self._forward()

            do_POST = do_PATCH = do_DELETE = do_PUT = do_HEAD = do_OPTIONS = do_GET

            def _forward(self):
                req_id = self.headers.get(REQUEST_ID_HEADER, "")
                length = int(self.headers.get("Content-Length") or 0)
                payload = self.rfile.read(length) if length else None
                out_headers = {k: v for k, v in self.headers.items() if k.lower() not in (REQUEST_ID_HEADER.lower(), "connection")}
                conn = http.client.HTTPConnection("127.0.0.1", upstream_port, timeout=timeout,
                                                  source_address=(self.client_address[0], 0))
                conn.request(self.command, self.path, body=payload, headers=out_headers)
                resp = conn.getresponse()
                body = resp.read()
                headers = [(n, v) for n, v in resp.getheaders() if n.lower() not in ("transfer-encoding", "connection", "content-length")]
                status = resp.status
                conn.close()
                with proxy.lock:
                    for kind in list(proxy.pending):
                        result = plant(kind, status, headers, body)
                        if result:
                            headers, body, where, path = result
                            proxy.pending.remove(kind)
                            proxy.ledger.append({"request": req_id, "kind": kind, "where": where, "path": path})
                            break
                self.send_response_only(status, resp.reason)
                for name, value in headers:
                    self.send_header(name, value)
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Connection", "close")
                self.end_headers()
                if self.command != "HEAD":
                    self.wfile.write(body)
                self.close_connection = True

        self.server = ThreadingHTTPServer(("127.0.0.1", listen_port), Handler)
        self.server.daemon_threads = True
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    def start(self):
        self.thread.start()
        return self

    def stop(self):
        self.server.shutdown()
        self.server.server_close()
