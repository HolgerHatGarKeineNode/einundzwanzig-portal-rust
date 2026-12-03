"""Write mode: run each scenario on its own fresh clones, then diff responses, DB state and side effects.

Per scenario (test-strategy 1.5): three clones of the TEMPLATE (r reference, a left, b right), the same
run fixtures applied to all three and checked equal by table hash; left app on a, right app on b (OLD-b
for calibration modes, NEW for --write). The left side sends all steps and drains its queue, then the
right side does the same; sequential, so each side has its own write window and the webhook sink knows
whose delivery it receives. The apps stop before the snapshot, so nothing writes while it is taken.

Verdict per scenario: PASS (no difference, no calibration failure), FAIL, or NOT-IMPLEMENTED when the
right side is NEW and NEW's route list lacks a route a step needs (reported, never a crash).
"""

from __future__ import annotations

import hashlib
import hmac
import json
import os
import re
import shutil
import subprocess
import time

from . import dbstate
from . import diff as diff_mod
from . import images, semantic, storage_roots
from .client import next_source_ip, send
from .config import build_app_env, new_root
from .errors import HarnessError
from .servers import migrate_new, new_env, start_new, start_old
from .sinks import WebhookSink

DRAIN_TIMEOUT_S = 300  # hang guard only
PORT_BASE = 8100
STEP_REF = re.compile(r"\{step:([^:}]+):([^}]+)\}")
WEBHOOK_HEADERS = ("content-type", "x-portal-event", "x-portal-delivery", "x-portal-timestamp", "x-portal-signature")
NORMALIZATIONS = {
    **dbstate.NORMALIZATIONS,
    "response-now-fields": "response JSON: created_at/updated_at/*_iso/... -> <now> inside the exchange's own window",
    "response-random-keys": "response JSON keys a step declares random_keys (revealed secrets, series uuids) -> <random:key>",
    "broadcast": "Pusher events compared as (path with app id -> <app>, name, channels, socket_id, data); a lone string "
                 "`channel` -> `channels: [channel]`; data parsed, "
                 "now-fields inside the side's write window -> <now>",
    "webhook": "deliveries compared as (path, Content-Type, X-Portal-Event, X-Portal-Delivery, X-Portal-Timestamp inside "
               "the side's window -> <now>, X-Portal-Signature verified with the fixture secret -> <valid>/<invalid>, "
               "body parsed with now-fields -> <now>); transport headers (User-Agent, Host, ...) not compared",
}


def new_route_patterns(binary, config, database, run_dir):
    """[(methods, compiled uri regex)] from NEW's `route:list --json`, or None when NEW cannot list routes."""
    if not (os.path.isabs(binary) and os.access(binary, os.X_OK)):
        return None
    log_path = os.path.join(run_dir, "new-routes.json")
    try:
        proc = subprocess.run([binary, "route:list", "--json"], cwd=new_root(config), env=new_env(config, database),
                              capture_output=True, text=True, timeout=120)
    except (OSError, subprocess.TimeoutExpired):
        return None
    if proc.returncode != 0:
        return None
    with open(log_path, "w") as fh:
        fh.write(proc.stdout)
    return parse_new_routes(json.loads(proc.stdout))


def parse_new_routes(entries):
    out = []
    for entry in entries:
        methods = entry.get("methods") or str(entry.get("method", "")).split("|")
        uri = (entry.get("uri") or entry.get("path") or "").lstrip("/")
        pattern = "^" + re.sub(r"\\\{[^/]*?\\\}", "[^/]+", re.escape(uri)) + "$"
        out.append(({m.upper() for m in methods}, re.compile(pattern)))
    return out


def missing_on_new(scenario_requests, patterns):
    """Step requests (method, path) no NEW route answers."""
    missing = []
    for method, path in scenario_requests:
        target = path.lstrip("/")
        if not any(method in methods and rx.match(target) for methods, rx in patterns):
            missing.append(f"{method} {path}")
    return missing


def resolve_path(path, captures):
    """Fill {step:<id>:<dotted path>} from this side's earlier JSON responses."""
    def value(match):
        cap = captures.get(match.group(1))
        if cap is None:
            raise HarnessError(f"step reference to {match.group(1)}, which has not run")
        try:
            node = json.loads(cap["body"])
            for part in match.group(2).split("."):
                node = node[int(part)] if isinstance(node, list) else node[part]
        except (ValueError, KeyError, IndexError, TypeError):
            return "missing-reference"
        return str(node)
    return STEP_REF.sub(value, path)


def drain(side_kind, config, database, run_dir, name, extra_env, binary, cwd=None):
    """Run the side's queue worker until the queue is empty. Returns the exit code."""
    if side_kind == "old":
        env = build_app_env(config, database)
        argv = ["php", "artisan", "queue:work", "database", "--stop-when-empty", "--sleep=0"]
        cwd = cwd or config["PARITY_OLD_ROOT"]
    else:
        env = new_env(config, database)
        argv, cwd = [binary, "queue:work", "--stop-when-empty"], cwd or new_root(config)
    env.update(extra_env)
    with open(os.path.join(run_dir, f"{name}-worker.log"), "ab") as log:
        try:
            return subprocess.run(argv, cwd=cwd, env=env, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                                  timeout=DRAIN_TIMEOUT_S).returncode
        except subprocess.TimeoutExpired:
            raise HarnessError(f"{name}: queue worker did not finish within {DRAIN_TIMEOUT_S}s") from None


MULTIPART_BOUNDARY = "parity-multipart-boundary-7d3c"
# Spatie FileAdder takes the file name from the path it is given; OLD passes the upload's temp path
# (UploadedFile::getRealPath(), PHP's temp name: php + random characters, 19 of them measured with PHP 8 on
# 2026-12-02, e.g. php1d8b7bog08vefzfWGG9), so stored file names,
# conversion names and URLs carry it.
UPLOAD_TEMP_NAME = re.compile(rb"php[A-Za-z0-9]{6,}(?=[-_.\"/]|$)")


def upload_fixtures():
    """{name: (file name, bytes, content type)}: deterministic pictures (lib/images.py scene) for upload steps."""
    import io

    out = {}
    for name, size, fmt, ctype in (("logo.png", (800, 600), "PNG", "image/png"), ("avatar.jpg", (640, 640), "JPEG", "image/jpeg")):
        buf = io.BytesIO()
        images._scene(*size).save(buf, fmt, **({"quality": 90} if fmt == "JPEG" else {}))
        out[name] = (name, buf.getvalue(), ctype)
    return out


def multipart(fields, files):
    """multipart/form-data body with a fixed boundary: (body, content type)."""
    parts = []
    for key, value in (fields or {}).items():
        parts.append(f'--{MULTIPART_BOUNDARY}\r\nContent-Disposition: form-data; name="{key}"\r\n\r\n{value}\r\n'.encode())
    for key, (filename, data, ctype) in files.items():
        parts.append(f'--{MULTIPART_BOUNDARY}\r\nContent-Disposition: form-data; name="{key}"; filename="{filename}"\r\n'
                     f"Content-Type: {ctype}\r\n\r\n".encode() + data + b"\r\n")
    parts.append(f"--{MULTIPART_BOUNDARY}--\r\n".encode())
    return b"".join(parts), f"multipart/form-data; boundary={MULTIPART_BOUNDARY}"


def headers_for(step, tokens):
    headers = {"Accept": "application/json"}
    if step["json"] is not None:
        headers["Content-Type"] = "application/json"
    if step["auth"]:
        headers["Authorization"] = f"Bearer {tokens[step['auth']]['bearer']}"
    return headers


def run_side(side, scenario, tokens, ips, uploads=None):
    """Send every step to one side. Returns {step id: capture}."""
    captures = {}
    for step, ip in zip(scenario["steps"], ips):
        if semantic.is_semantic(step):
            captures[step["id"]] = {**side["driver"].run(step, captures), "t0": time.time(), "t1": time.time()}
            continue
        headers = headers_for(step, tokens)
        if step.get("files"):
            body, headers["Content-Type"] = multipart(step["json"], {k: uploads[v] for k, v in step["files"].items()})
        else:
            body = None if step["json"] is None else json.dumps(step["json"]).encode()
        target = resolve_path(step["path"], captures)
        cap = send(side["port"], step["method"], target, headers, ip, f"{scenario['id']}:{step['id']}", body)
        cap["target"] = target
        captures[step["id"]] = cap
    return captures


def _replace_keys(value, keys):
    if isinstance(value, dict):
        return {k: (f"<random:{k}>" if k in keys and v is not None else _replace_keys(v, keys)) for k, v in value.items()}
    if isinstance(value, list):
        return [_replace_keys(v, keys) for v in value]
    return value


def with_random_keys(capture, keys):
    if not keys or "json" not in diff_mod.content_type(capture):
        return capture
    try:
        doc = json.loads(capture["body"])
    except ValueError:
        return capture
    return {**capture, "body": json.dumps(_replace_keys(doc, set(keys))).encode()}


def _upload_names(capture, step):
    if not step.get("files"):
        return capture
    return {**capture, "body": UPLOAD_TEMP_NAME.sub(b"<upload>", capture["body"])}


def file_differences(roots, id_maps):
    """Public-disk files of both sides: the same paths (media ids translated through the id map, upload temp
    names -> <upload>), originals byte-equal (sha256), conversions and responsive images within the image
    tolerance of the read mode (lib/images.py)."""
    media_map = {json.loads(r)[0]: json.loads(l)[0] for r, l in id_maps.get("media", {}).items()}

    def norm(rel, translate):
        parts = rel.split(os.sep)
        if translate and parts[0].isdigit():
            parts[0] = str(media_map.get(int(parts[0]), parts[0]))
        return UPLOAD_TEMP_NAME.sub(b"<upload>", "/".join(parts).encode()).decode()

    left = {norm(rel, False): full for rel, full in storage_roots.files(roots["left"]).items()}
    right = {norm(rel, True): full for rel, full in storage_roots.files(roots["right"]).items()}
    out = []
    if set(left) != set(right):
        out.append({"where": "files", "kind": "paths", "path": "", "left": sorted(set(left) - set(right)),
                    "right": sorted(set(right) - set(left))})
    for rel in sorted(set(left) & set(right)):
        with open(left[rel], "rb") as fh:
            lb = fh.read()
        with open(right[rel], "rb") as fh:
            rb = fh.read()
        if "/conversions/" in rel or "/responsive-images/" in rel:
            for path, detail, a, b in images.compare(lb, rb):
                out.append({"where": "files", "kind": "image", "path": f"{rel}{path[len('$image'):]}", "detail": detail,
                            "left": a, "right": b})
        elif hashlib.sha256(lb).digest() != hashlib.sha256(rb).digest():
            out.append({"where": "files", "kind": "sha256", "path": rel, "left": hashlib.sha256(lb).hexdigest(),
                        "right": hashlib.sha256(rb).hexdigest()})
    return out


def response_differences(scenario, left, right, windows):
    """Step by step. Now-fields count from the side's FIRST request: a later response repeats timestamps an
    earlier step of the same side wrote (an update returns the created_at of the store before it)."""
    out = []
    for step in scenario["steps"]:
        lc = with_random_keys(_upload_names({**left[step["id"]], "t0": windows["left"][0]}, step), step["random_keys"])
        rc = with_random_keys(_upload_names({**right[step["id"]], "t0": windows["right"][0]}, step), step["random_keys"])
        diffs, _ = diff_mod.compare(lc, rc, "write")
        if lc["target"] != rc["target"]:
            diffs.append({"where": "target", "path": "", "detail": "resolved path", "left": lc["target"], "right": rc["target"]})
        for d in diffs:
            out.append({"where": f"response:{step['id']}", "part": d["where"], "kind": d["where"], "path": d["path"],
                        "detail": d["detail"], "left": d["left"], "right": d["right"]})
    return out


def event_channels(event):
    """The Pusher HTTP API takes one channel as `channel` or as `channels: [..]`, and Reverb reads both alike
    (EventsController: `Arr::wrap($payload['channels'] ?? $payload['channel'] ?? [])`). pusher-php-server
    sends a single channel as `channel`, NEW's reverb driver always as `channels`. Only a lone string
    `channel` is rewritten; any other shape compares raw."""
    if event.get("channels") is None and "channel" in event and isinstance(event["channel"], str):
        return [event["channel"]]
    if "channel" in event:
        return {"channel": event["channel"], "channels": event.get("channels")}
    return event.get("channels")


def broadcast_view(items, window):
    out = []
    for item in items:
        event = item["event"]
        try:
            data = json.loads(event.get("data")) if isinstance(event.get("data"), str) else event.get("data")
        except ValueError:
            data = event.get("data")
        out.append({"path": re.sub(r"/apps/[^/]+/", "/apps/<app>/", item["path"]), "name": event.get("name"),
                    "channels": event_channels(event), "socket_id": event.get("socket_id"),
                    "data": diff_mod.normalize_now_fields(data, window[0], window[1])})
    return out


def webhook_view(items, window, secret):
    out = []
    for item in items:
        h, raw = item["headers"], item["body"]
        ts = h.get("x-portal-timestamp", "")
        expected = hmac.new(secret.encode(), ts.encode() + b"." + raw, hashlib.sha256).hexdigest() if secret else ""
        try:
            in_window = window[0] - 1.0 <= int(ts) <= window[1] + 1.0
        except ValueError:
            in_window = False
        try:
            body = diff_mod.normalize_now_fields(json.loads(raw), window[0], window[1])
        except ValueError:
            body = raw.decode("utf-8", "replace")
        headers = {k: h.get(k) for k in WEBHOOK_HEADERS}
        headers["x-portal-timestamp"] = "<now>" if in_window else ts
        headers["x-portal-signature"] = ("<valid>" if expected and hmac.compare_digest(expected, h.get("x-portal-signature", ""))
                                         else "<invalid>")
        out.append({"path": item["path"], "headers": headers, "body": body})
    return out


def list_differences(where, left, right):
    if len(left) != len(right):
        return [{"where": where, "kind": "count", "path": "", "left": len(left), "right": len(right)}]
    out = []
    for i, (lv, rv) in enumerate(zip(left, right)):
        for part in sorted(set(lv) | set(rv)):
            for path, detail, a, b in diff_mod.json_diff(lv.get(part), rv.get(part), f"[{i}].{part}"):
                out.append({"where": where, "kind": part, "path": path, "detail": detail, "left": a, "right": b})
    return out


def _count_ok(expected, got):
    if expected is None:
        return True
    if isinstance(expected, str) and expected.startswith("min:"):
        return got >= int(expected[4:])
    return got == expected


def calibration(scenario, left, facts, effects, queue_left, left_files=0):
    """What OLD (left) must have done for the scenario to test what it claims."""
    fails = []
    if not _count_ok(scenario["expect"].get("files"), left_files):
        fails.append(f"OLD wrote {left_files} files to its public disk, scenario expects {scenario['expect'].get('files')}")
    for step in scenario["steps"]:
        got = left[step["id"]]["status"]
        if got != step["expect_status"]:
            fails.append(f"step {step['id']}: OLD answered {got}, scenario expects {step['expect_status']}")
    touched = set(facts["touched"]["left"])
    extra = touched - set(scenario["tables"]) - dbstate.ALWAYS_ALLOWED
    if extra:
        fails.append(f"OLD touched undeclared tables {sorted(extra)}")
    expect = scenario["expect"]
    for table, n in expect.get("inserted", {}).items():
        got = facts["inserted"].get(table, [0, 0])[0]
        if got != n:
            fails.append(f"OLD inserted {got} rows into {table}, scenario expects {n}")
    for table in expect.get("untouched", []):
        if table in touched:
            fails.append(f"OLD touched {table}, scenario expects it untouched")
    for kind in ("broadcasts", "webhooks"):
        if not _count_ok(expect.get(kind), len(effects["left"][kind])):
            fails.append(f"OLD produced {len(effects['left'][kind])} {kind}, scenario expects {expect.get(kind)}")
    if any(w["headers"]["x-portal-signature"] != "<valid>" for w in effects["left_views"]["webhooks"]):
        fails.append("an OLD webhook delivery carries a signature the fixture secret does not verify")
    if effects["unattributed"]:
        fails.append(f"{effects['unattributed']} side effect(s) arrived outside a drain window or with an unknown app id")
    if queue_left["failed_jobs"]:
        fails.append(f"OLD failed jobs: {queue_left['failed_jobs']}")
    if queue_left["jobs"]:
        fails.append(f"OLD left jobs in the queue after the drain: {queue_left['jobs']}")
    return fails


def identity(d):
    """What a difference is about, for the mutation probe: (where, column/part/kind)."""
    where = d["where"]
    if where.startswith("db:"):
        return (where, d.get("column") or d["kind"])
    if where.startswith("response:"):
        return (where, d["part"])
    return (where, d["kind"])


class WriteRun:
    """Run-level state shared by the scenarios: config, db, fixtures, sinks."""

    def __init__(self, config, db, stamp, run_dir, right_kind, binary, fixtures_sql, tokens, secret, broadcast, webhook,
                 log, keep=False):
        self.config, self.db, self.stamp, self.run_dir = config, db, stamp, run_dir
        self.right_kind, self.binary = right_kind, binary
        self.fixtures_sql, self.tokens, self.secret = fixtures_sql, tokens, secret
        self.broadcast, self.webhook = broadcast, webhook
        self.log, self.keep = log, keep
        self.catalog = None
        self.uploads = upload_fixtures()
        self.mapping = {"login": {}, "scenarios": {}}

    def side_env(self, side, ca_env):
        return {**self.broadcast.env(side, "parity-broadcast-secret"), "REVERB_SERVER_PATH": "", **ca_env}

    def run(self, index, scenario, ca_env, plant=None):
        from .db import clone_name
        names = {s: clone_name(self.stamp, f"w{index}{c}") for s, c in (("ref", "r"), ("left", "a"), ("right", "b"))}
        created, servers = [], []
        try:
            for side, name in names.items():
                self.db.clone(name)
                created.append(name)
                if side == "right" and self.right_kind == "new":
                    failure = self.migrate_new_side(name, index)
                    if failure:
                        return {"id": scenario["id"], "domain": scenario["domain"], "status": "FAIL",
                                "differences": [{"where": "new:migrate", "kind": "migrate", "path": "", "detail": failure,
                                                 "left": None, "right": None}],
                                "calibration_failures": [], "clones": names}
                self.db.execute(name, self.fixtures_sql)
            if self.catalog is None:
                self.catalog = dbstate.Catalog(self.db, names["ref"])
            before = dbstate.table_hashes(self.db, names["ref"], self.catalog)
            for side in ("left", "right"):
                if dbstate.table_hashes(self.db, names[side], self.catalog) != before:
                    raise HarnessError(f"{scenario['id']}: fixture state of {names[side]} differs from the reference clone")
            ports = {"left": PORT_BASE + 2 * index, "right": PORT_BASE + 2 * index + 1}
            envs = {s: self.side_env(s, ca_env) for s in ("left", "right")}
            # Per-side storage: uploads, compiled views and caches never land in OLD's or NEW's own tree.
            roots, cwds = {}, {"left": None, "right": None}
            roots["left"], env = storage_roots.old_storage(self.run_dir, f"w{index}a", self.config)
            envs["left"].update(env)
            if self.right_kind == "old":
                roots["right"], env = storage_roots.old_storage(self.run_dir, f"w{index}b", self.config)
            else:
                cwds["right"], roots["right"], env = storage_roots.new_base(self.run_dir, f"w{index}b", self.config)
            envs["right"].update(env)
            guard = storage_roots.snapshot(storage_roots.public_disks(self.config))
            left_server = start_old(f"w{index}-old-a", ports["left"], self.config, names["left"], self.run_dir, envs["left"])
            servers.append(left_server)
            if self.right_kind == "old":
                right_server = start_old(f"w{index}-old-b", ports["right"], self.config, names["right"], self.run_dir, envs["right"])
            else:
                right_server = start_new(f"w{index}-new", ports["right"], self.config, names["right"], self.run_dir,
                                         self.binary, envs["right"], cwd=cwds["right"])
            servers.append(right_server)
            for s in servers:
                s.wait_ready()
            ips = [next_source_ip() for _ in scenario["steps"]]
            captures, windows = {}, {}
            self.broadcast.recorder.take()
            self.webhook.recorder.take()
            for side in ("left", "right"):
                kind = "old" if side == "left" else self.right_kind
                t0 = time.time()
                driver = semantic.SideDriver(kind, ports[side], scenario, self.mapping, f"w{index}-{side}",
                                             db_exec=lambda sql, n=names[side]: self.db.execute(n, sql))
                captures[side] = run_side({"port": ports[side], "driver": driver}, scenario, self.tokens, ips, self.uploads)
                self.webhook.recorder.side = side
                code = drain(kind, self.config, names[side], self.run_dir, f"w{index}-{side}", envs[side], self.binary,
                             cwds[side])
                self.webhook.recorder.side = None
                windows[side] = (t0, time.time())
                if code != 0:
                    raise HarnessError(f"{scenario['id']}: {side} queue worker exited {code}, see w{index}-{side}-worker.log")
            for s in servers:
                s.stop()
            storage_roots.untouched_guard(guard)
            effects = self.collect_effects(windows)
            planted = plant(self, names, windows, captures, effects) if plant else None
            queue = {"left": dbstate.queue_summary(self.db, names["left"], "old"),
                     "right": dbstate.queue_summary(self.db, names["right"], self.right_kind)}
            db_diffs, facts = dbstate.compare_state(self.db, self.catalog, names, windows, before)
            for side in ("left", "right"):
                extra = dbstate.extra_tables(self.db, names[side], self.catalog)
                if extra:
                    db_diffs.append({"where": "db:schema", "kind": "extra-tables", "path": "", "key": side,
                                     "left": extra if side == "left" else [], "right": extra if side == "right" else []})
            files = file_differences(roots, facts["id_maps"])
            differences = (response_differences(scenario, captures["left"], captures["right"], windows) + db_diffs + files
                           + list_differences("broadcast", effects["left_views"]["broadcasts"], effects["right_views"]["broadcasts"])
                           + list_differences("webhook", effects["left_views"]["webhooks"], effects["right_views"]["webhooks"]))
            for part in ("jobs", "failed_jobs"):
                if queue["left"][part] != queue["right"][part]:
                    differences.append({"where": f"queue:{part}", "kind": "list", "path": "", "left": queue["left"][part],
                                        "right": queue["right"][part]})
            calib = calibration(scenario, captures["left"], facts, effects, queue["left"],
                                len(storage_roots.files(roots["left"])))
            result = {"id": scenario["id"], "domain": scenario["domain"], "status": "PASS" if not differences and not calib else "FAIL",
                      "differences": differences, "calibration_failures": calib, "facts": facts, "queue": queue,
                      "statuses": {st["id"]: [captures["left"][st["id"]]["status"], captures["right"][st["id"]]["status"]]
                                   for st in scenario["steps"]},
                      "side_effects": {s: {k: len(v) for k, v in effects[s].items()} for s in ("left", "right")},
                      "windows": windows, "clones": names}
            if planted is not None:
                result["planted"] = planted
            return result
        finally:
            for s in servers:
                s.stop()
            self.webhook.recorder.side = None
            if not self.keep:
                for name in created:
                    self.db.drop(name)
                # Real directories only; rmtree unlinks the symlinks of a NEW base without following them.
                for path in (os.path.join(self.run_dir, "storage", f"w{index}a"), os.path.join(self.run_dir, "storage", f"w{index}b"),
                             os.path.join(self.run_dir, "new-base", f"w{index}b")):
                    if os.path.isdir(path) and not os.path.islink(path):
                        shutil.rmtree(path)

    def migrate_new_side(self, database, index):
        """NEW's `migrate --force` on its clone, before the fixture: on a base clone (OLD's migrations recorded,
        so no schema dump load) it runs only NEW's own pending migrations, today the queue_* tables. Without
        them NEW cannot dispatch a job. Returns None, or why it failed."""
        outcome = migrate_new(self.config, database, self.run_dir, self.binary, log_name=f"w{index}-new-migrate.log")
        if outcome is None:
            return f"NEW binary not runnable for migrate ({self.binary})"
        code, log_path = outcome
        if code != 0:
            return f"NEW migrate --force exited {code} on the base clone, see {log_path}"
        missing = sorted(dbstate.NEW_QUEUE_TABLES - {r[0] for r in self.db.rows(
            database, "select table_name from information_schema.tables where table_schema = 'public'")})
        if missing:
            return f"NEW migrate --force left the queue tables missing: {missing}"
        return None

    def collect_effects(self, windows):
        broadcasts, webhooks = self.broadcast.recorder.take(), self.webhook.recorder.take()
        effects = {"left": {"broadcasts": [], "webhooks": []}, "right": {"broadcasts": [], "webhooks": []}, "unattributed": 0}
        for kind, items in (("broadcasts", broadcasts), ("webhooks", webhooks)):
            for item in items:
                if item["side"] in ("left", "right"):
                    effects[item["side"]][kind].append(item)
                else:
                    effects["unattributed"] += 1
        for side in ("left", "right"):
            effects[f"{side}_views"] = {"broadcasts": broadcast_view(effects[side]["broadcasts"], windows[side]),
                                        "webhooks": webhook_view(effects[side]["webhooks"], windows[side], self.secret)}
        return effects


def plant_mutations(run, names, windows, captures, effects):
    """Write mutation probe: plant one difference per class on the right side, plus a negative control.

    Returns {"expect": [identities that must be reported], "control": [identities that must NOT be]}."""
    db, right = run.db, names["right"]
    one = lambda sql: (db.rows(right, sql) or [[None]])[0][0]
    event = one("select max(id) from meetup_events")
    first_change = one(f"select min(id) from api_changes where occurred_at >= {dbstate.ts_sql(windows['right'][0] - 1)}")
    last_delivery = one(f"select max(id) from webhook_deliveries where created_at >= {dbstate.ts_sql(windows['right'][0] - 1)}")
    if not (event and first_change and last_delivery and effects["right"]["broadcasts"] and effects["right"]["webhooks"]):
        raise HarnessError("write mutation probe: the reference scenario produced no event/change/delivery/broadcast/"
                           "webhook on the right side, so the probe has nothing to plant into")
    db.execute(right, f"""
        INSERT INTO api_changes (resource, resource_id, action, country_code, city_id, payload, occurred_at, user_id)
          SELECT resource, resource_id, action, country_code, city_id, payload, occurred_at, user_id
          FROM api_changes WHERE id = {first_change};
        UPDATE meetup_events SET title = title || ' (mutated)', updated_at = updated_at - interval '1 day' WHERE id = {event};
        DELETE FROM webhook_deliveries WHERE id = {last_delivery};
    """)
    # Negative control: a different timestamp that still lies inside the right side's window. floor(t1 + 1 s) is
    # within the 1 s tolerance after the window end and later than every value the side wrote (Laravel writes
    # whole seconds, all before t1), so it differs from the original.
    control = dbstate.ts_sql(windows["right"][1] + 1)
    before = one(f"select occurred_at::text from api_changes where id = {first_change}")
    db.execute(right, f"UPDATE api_changes SET occurred_at = {control} WHERE id = {first_change}")
    if one(f"select occurred_at::text from api_changes where id = {first_change}") == before:
        raise HarnessError("write mutation probe: the negative control did not change the value it claims to change")
    effects["right_views"]["broadcasts"].pop()
    body = effects["right_views"]["webhooks"][0]["body"]
    if isinstance(body, dict):
        effects["right_views"]["webhooks"][0]["body"] = {**body, "action": "mutated"}
    first_step = next(iter(captures["right"]))
    cap = captures["right"][first_step]
    doc = json.loads(cap["body"])
    target = doc.get("data", doc) if isinstance(doc, dict) else doc
    target["title"] = "mutated by the probe"
    captures["right"][first_step] = {**cap, "body": json.dumps(doc).encode()}
    return {"expect": [["db:api_changes", "inserted-count"], ["db:meetup_events", "title"],
                       ["db:meetup_events", "updated_at"], ["db:webhook_deliveries", "inserted-count"],
                       ["broadcast", "count"], ["webhook", "body"], [f"response:{first_step}", "body"]],
            "control": [["db:api_changes", "occurred_at"]]}


def probe_verdict(result):
    planted = {tuple(x) for x in result["planted"]["expect"]}
    control = {tuple(x) for x in result["planted"]["control"]}
    reported = {identity(d) for d in result["differences"]}
    return {"planted": sorted(planted), "reported": sorted(reported), "missed": sorted(planted - reported),
            "unexpected": sorted(reported - planted), "control_reported": sorted(control & reported),
            "ok": planted == reported and not (control & reported) and not result["calibration_failures"]}


def start_webhook_sink(cert, key):
    return WebhookSink(cert, key).start()
