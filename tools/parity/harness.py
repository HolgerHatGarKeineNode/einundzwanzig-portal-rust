"""Parity harness orchestrator. Start it through run.sh, never directly.

run.sh starts a host-side Postgres bridge (unix socket -> 127.0.0.1:5433) and
re-executes this file with --inner inside a fresh user + network + mount
namespace. Inside, the only interface is loopback, name resolution through
systemd-resolved's socket is masked, and the apps reach Postgres only through
the bridge. See README section in run.sh for modes and exit codes.
"""

from __future__ import annotations

import argparse
import base64
import concurrent.futures as cf
import datetime as dt
import http.client
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import threading
import time
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from lib import corpus as corpus_mod  # noqa: E402
from lib import diff as diff_mod  # noqa: E402
from lib import inventory  # noqa: E402
from lib.mutation_proxy import REQUEST_ID_HEADER, MutationProxy  # noqa: E402

WORK = os.path.join(HERE, ".work")
NEW_ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
HOST_HEADER = "portal.test"
PORT_OLD, PORT_NEW, PORT_OLD_B, PORT_PROXY = 8001, 8002, 8011, 8012
PREFLIGHT_IP = "127.0.1.1"
REQUEST_TIMEOUT_S = 120  # hang guard only
START_TIMEOUT_S = 60     # hang guard only
EGRESS_LOG = re.compile(r"Could not resolve host|cURL error|getaddrinfo|php_network_getaddresses|Network is unreachable|Connection refused", re.I)
# Keys the harness takes from OLD's .env at run time; values are never printed or written.
OLD_ENV_KEYS = ("APP_KEY", "CIPHERSWEET_KEY")
CREDENTIAL_KEY = re.compile(r"PASSWORD|SECRET|TOKEN|ACCESS_KEY|_KEY$|_KEY_ID$")


class HarnessError(Exception):
    pass


def log(msg):
    print(f"[parity] {msg}", file=sys.stderr, flush=True)


# --------------------------------------------------------------------------- env

def read_dotenv(path):
    values = {}
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            line = line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, value = line.split("=", 1)
            key, value = key.strip().removeprefix("export ").strip(), value.strip()
            if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
                value = value[1:-1]
            values[key] = value
    return values


def build_app_env(config, database):
    """Env for the app under test: parity.env + two keys from OLD .env + per-clone database.

    Laravel's dotenv never overrides an existing variable, and it always reads
    OLD's .env (APP_ENV=production looks for .env.production, which does not
    exist). So keys set here win; credential-like keys of the dev .env are
    exported empty so they never reach the app; the remaining dev keys (names in
    the run report) still flow in. Blanking ALL of them breaks the app: an empty
    APP_MAINTENANCE_DRIVER beats the config default and every request 500s."""
    old_root = config["PARITY_OLD_ROOT"]
    old_dotenv = read_dotenv(os.path.join(old_root, ".env"))
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": os.path.join(WORK, "home"), "LANG": "C.UTF-8"}
    for key in old_dotenv:
        if CREDENTIAL_KEY.search(key):
            env[key] = ""
    app_settings = {k: v for k, v in config.items() if not k.startswith("PARITY_")}
    env.update(app_settings)
    for key in OLD_ENV_KEYS:
        if not old_dotenv.get(key):
            raise HarnessError(f"{key} missing in OLD .env")
        env[key] = old_dotenv[key]
    env["DB_DATABASE"] = database
    return env


def dotenv_passthrough(config):
    """Names (never values) of OLD .env keys that reach the app unchanged."""
    old_dotenv = read_dotenv(os.path.join(config["PARITY_OLD_ROOT"], ".env"))
    return sorted(k for k in old_dotenv if k not in config and k not in OLD_ENV_KEYS and k != "DB_DATABASE" and not CREDENTIAL_KEY.search(k))


def load_config():
    path = os.path.join(WORK, "parity.env")
    if not os.path.exists(path):
        raise HarnessError(f"missing {path} (run.sh creates it from parity.env.example)")
    config = read_dotenv(path)
    old_root = config.get("PARITY_OLD_ROOT", "../einundzwanzig-portal")
    config["PARITY_OLD_ROOT"] = os.path.normpath(os.path.join(NEW_ROOT, old_root))
    return config


# --------------------------------------------------------------------------- db

class Db:
    def __init__(self, config):
        self.host, self.port = config["DB_HOST"], config["DB_PORT"]
        self.user, self.password = config["DB_USERNAME"], config["DB_PASSWORD"]
        self.base = config["PARITY_BASE_DB"]

    def _psql(self, database, sql):
        env = {"PATH": os.environ["PATH"], "PGPASSWORD": self.password, "PGCONNECT_TIMEOUT": "10"}
        proc = subprocess.run(["psql", "-h", self.host, "-p", self.port, "-U", self.user, "-d", database,
                               "-X", "-At", "-v", "ON_ERROR_STOP=1", "-c", sql],
                              capture_output=True, text=True, env=env, timeout=600)
        if proc.returncode != 0:
            raise HarnessError(f"psql on {database} failed: {proc.stderr.strip()[:500]}")
        return proc.stdout

    def rows(self, database, query):
        out = self._psql(database, f"select coalesce(json_agg(row(t.*)), '[]') from ({query}) t")
        return [list(r.values()) for r in json.loads(out)]

    def execute(self, database, sql):
        return self._psql(database, sql)

    def clone(self, name):
        self.execute("postgres", f'CREATE DATABASE "{name}" TEMPLATE "{self.base}"')
        # Production keeps its cache in Redis, so the dump has no cache tables;
        # CACHE_STORE=database needs them. Same harness fixture on every clone.
        self.execute(name, """
            CREATE TABLE IF NOT EXISTS cache (key varchar(255) PRIMARY KEY, value text NOT NULL, expiration bigint NOT NULL);
            CREATE INDEX IF NOT EXISTS cache_expiration_index ON cache (expiration);
            CREATE TABLE IF NOT EXISTS cache_locks (key varchar(255) PRIMARY KEY, owner varchar(255) NOT NULL, expiration bigint NOT NULL);
            CREATE INDEX IF NOT EXISTS cache_locks_expiration_index ON cache_locks (expiration);
        """)

    def reset_volatile(self, name):
        self.execute(name, "TRUNCATE cache, cache_locks, sessions, jobs")

    def drop(self, name):
        self.execute("postgres", f'DROP DATABASE IF EXISTS "{name}" WITH (FORCE)')


# --------------------------------------------------------------------------- servers

class Server:
    def __init__(self, name, port, argv, cwd, env, log_path):
        self.name, self.port, self.log_path = name, port, log_path
        self.log = open(log_path, "wb")
        self.proc = subprocess.Popen(argv, cwd=cwd, env=env, stdout=self.log, stderr=subprocess.STDOUT,
                                     stdin=subprocess.DEVNULL, start_new_session=True)

    def wait_ready(self):
        deadline = time.time() + START_TIMEOUT_S
        while time.time() < deadline:
            if self.proc.poll() is not None:
                raise HarnessError(f"{self.name} exited early (code {self.proc.returncode}), see {self.log_path}")
            try:
                socket.create_connection(("127.0.0.1", self.port), timeout=0.5).close()
                return self
            except OSError:
                time.sleep(0.1)
        raise HarnessError(f"{self.name} not listening on {self.port} after {START_TIMEOUT_S}s")

    def stop(self):
        if self.proc.poll() is None:
            try:
                os.killpg(self.proc.pid, signal.SIGTERM)
                self.proc.wait(timeout=10)
            except (ProcessLookupError, subprocess.TimeoutExpired):
                try:
                    os.killpg(self.proc.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
        self.log.close()


def start_old(name, port, config, database, run_dir):
    env = build_app_env(config, database)
    argv = ["php", "artisan", "serve", "--host=127.0.0.1", f"--port={port}", "--no-reload", "--tries=0"]
    return Server(name, port, argv, config["PARITY_OLD_ROOT"], env, os.path.join(run_dir, f"{name}.log"))


def start_new(name, port, config, database, run_dir):
    binary = os.path.join(NEW_ROOT, "target", "release", "einundzwanzig-portal-rust")
    if not os.access(binary, os.X_OK):
        return None
    env = build_app_env(config, database)
    # NEW's database cache expects a timestamp `expiration`; prod's Redis cache is unreachable in the netns.
    env.update({"SERVER_HOST": "127.0.0.1", "SERVER_PORT": str(port), "DB_CONNECTION": "postgres", "CACHE_STORE": "memory",
                "DATABASE_URL": f"postgres://{config['DB_USERNAME']}:{config['DB_PASSWORD']}@{config['DB_HOST']}:{config['DB_PORT']}/{database}"})
    return Server(name, port, [binary], NEW_ROOT, env, os.path.join(run_dir, f"{name}.log"))


# --------------------------------------------------------------------------- http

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


def send(port, method, target, headers, src_ip, request_id=None):
    hdrs = {"Host": HOST_HEADER, **headers}
    if request_id:
        hdrs[REQUEST_ID_HEADER] = request_id
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=REQUEST_TIMEOUT_S, source_address=(src_ip, 0))
    t0 = time.time()
    try:
        conn.request(method, target, headers=hdrs)
        resp = conn.getresponse()
        body = resp.read()
        t1 = time.time()
        return {"status": resp.status, "headers": [list(h) for h in resp.getheaders()], "body": body, "t0": t0, "t1": t1}
    finally:
        conn.close()


def encode_capture(capture):
    return {**capture, "body": base64.b64encode(capture["body"]).decode()}


# --------------------------------------------------------------------------- egress

def egress_check(config):
    """Facts about the namespace, measured, not assumed. Raises if any is violated."""
    facts, problems = {}, []
    links = subprocess.run(["ip", "-o", "link"], capture_output=True, text=True).stdout.split("\n")
    names = sorted({line.split(":")[1].strip() for line in links if line.strip()})
    facts["links"] = ",".join(names)
    if names != ["lo"]:
        problems.append(f"interfaces besides lo: {names}")
    routes = (subprocess.run(["ip", "route"], capture_output=True, text=True).stdout.strip()
              + subprocess.run(["ip", "-6", "route"], capture_output=True, text=True).stdout.strip())
    non_lo = [r for r in routes.split("\n") if r.strip() and " dev lo" not in r]
    facts["routes_off_lo"] = len(non_lo)
    if non_lo:
        problems.append(f"routes leaving lo: {non_lo}")
    nameservers = re.findall(r"^nameserver\s+(\S+)", open("/etc/resolv.conf").read(), re.M)
    for ns in nameservers + ["192.0.2.1"]:
        sock = socket.socket(socket.AF_INET6 if ":" in ns else socket.AF_INET)
        sock.settimeout(2)
        try:
            sock.connect((ns, 53 if ns in nameservers else 443))
            problems.append(f"TCP connect to {ns} succeeded")
        except OSError as exc:
            facts[f"connect_{ns}"] = f"errno{exc.errno}"
        finally:
            sock.close()
    php = subprocess.run(["php", "-r", 'echo gethostbyname("example.org"), "|", '
                          '(@fsockopen("192.0.2.1", 443, $e, $s, 2) ? "CONNECTED" : "errno".$e);'],
                         capture_output=True, text=True, timeout=30).stdout.strip()
    facts["php_resolve_example.org|php_fsockopen_192.0.2.1"] = php
    if not php.startswith("example.org|errno"):
        problems.append(f"PHP egress control did not fail: {php}")
    try:
        socket.create_connection(("127.0.0.1", 5432), timeout=1).close()
        problems.append("host loopback 127.0.0.1:5432 reachable from inside the namespace")
    except OSError as exc:
        facts["host_loopback_5432"] = f"errno{exc.errno}"
    return facts, problems


# --------------------------------------------------------------------------- run

def route_list(config, database, run_dir):
    env = build_app_env(config, database)
    proc = subprocess.run(["php", "artisan", "route:list", "--json"], cwd=config["PARITY_OLD_ROOT"], env=env,
                          capture_output=True, text=True, timeout=300)
    if proc.returncode != 0:
        raise HarnessError(f"route:list failed: {proc.stderr.strip()[:400]}")
    with open(os.path.join(run_dir, "old-routes.json"), "w") as fh:
        fh.write(proc.stdout)
    return json.loads(proc.stdout)


def preflight(db, sides, country_id):
    """Each app must return the sentinel inserted into ITS clone and not the other's."""
    sentinels = {}
    for side in sides:
        token = f"parity-sentinel-{side['name']}-{uuid.uuid4().hex[:12]}"
        db.execute(side["db"], f"INSERT INTO cities (name, slug, country_id, longitude, latitude) "
                               f"VALUES ('{token}', '{token}', {country_id}, 0, 0)")
        sentinels[side["name"]] = token
    try:
        for side in sides:
            resp = send(side["port"], "GET", f"/api/cities?search=parity-sentinel-", {"Accept": "application/json"}, PREFLIGHT_IP)
            body = resp["body"].decode("utf-8", "replace")
            own = sentinels[side["name"]]
            foreign = [t for n, t in sentinels.items() if n != side["name"]]
            if resp["status"] != 200 or own not in body:
                raise HarnessError(f"preflight: {side['name']} (port {side['port']}) did not return the sentinel of "
                                   f"database {side['db']} (status {resp['status']}): it reads another database, "
                                   f"or the route is missing or broken; see its log")
            if any(t in body for t in foreign):
                raise HarnessError(f"preflight: {side['name']} sees a sentinel of another clone")
    finally:
        for side in sides:
            db.execute(side["db"], f"DELETE FROM cities WHERE slug LIKE 'parity-sentinel-%'")
            db.reset_volatile(side["db"])
    return {s["name"]: "ok" for s in sides}


def exchange(req, left_port, right_port):
    """Send one corpus request to left, then immediately to right (chains: follow left)."""
    results = []
    target, page = req["target"], 0
    while True:
        ip = next_source_ip()
        rid = req["id"] if page == 0 else f"{req['id']}@page{page}"
        left = send(left_port, req["method"], target, req["headers"], ip, rid)
        right = send(right_port, req["method"], target, req["headers"], ip, rid)
        results.append((rid, target, left, right))
        if req["kind"] != "chain" or page >= 200:
            return results
        try:
            doc = json.loads(left["body"])
        except ValueError:
            return results
        if not (isinstance(doc, dict) and doc.get("has_more") and doc.get("next_since") is not None):
            return results
        base, _, query = req["target"].partition("?")
        params = [p for p in query.split("&") if p and not p.startswith("since=")]
        target = base + "?" + "&".join([f"since={doc['next_since']}"] + params)
        page += 1


def run_corpus(requests, left_port, right_port, workers, captures_path):
    pairs = []
    with cf.ThreadPoolExecutor(max_workers=workers) as pool:
        futures = [pool.submit(exchange, req, left_port, right_port) for req in requests]
        for req, fut in zip(requests, futures):
            for rid, target, left, right in fut.result():
                pairs.append((req, rid, target, left, right))
    with open(captures_path, "w") as fh:
        for req, rid, target, left, right in pairs:
            fh.write(json.dumps({"id": rid, "route": req["route"], "target": target,
                                 "left": encode_capture(left), "right": encode_capture(right)}) + "\n")
    return pairs


def diff_pairs(pairs, accepted):
    report = {"differences": [], "accepted": [], "info": [], "flagged": 0}
    for req, rid, target, left, right in pairs:
        diffs, infos = diff_mod.compare(left, right, "read")
        for d in diffs:
            entry = {"request": rid, "route": req["route"], "target": target, **d}
            idx = accepted.match(req["route"], d)
            if idx is None:
                report["differences"].append(entry)
            else:
                report["accepted"].append({**entry, "accepted_entry": idx})
            if d.get("flag"):
                report["flagged"] += 1
        for i in infos:
            report["info"].append({"request": rid, **i})
    report["stale_accepted"] = accepted.stale()
    return report


def count_egress_log_lines(paths):
    total = 0
    for path in paths:
        with open(path, "rb") as fh:
            total += sum(1 for line in fh if EGRESS_LOG.search(line.decode("utf-8", "replace")))
    return total


def inner(args):
    config = load_config()
    stamp = dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    mode = "selftest" if args.selftest else "mutation-probe" if args.mutation_probe else "inventory" if args.inventory else "read"
    run_dir = os.path.join(WORK, "runs", f"{stamp}-{mode}")
    os.makedirs(run_dir, mode=0o700)
    os.makedirs(os.path.join(WORK, "home"), mode=0o700, exist_ok=True)

    facts, problems = egress_check(config)
    log("egress: " + " ".join(f"{k}={v}" for k, v in facts.items()))
    if problems:
        raise HarnessError("egress isolation violated: " + "; ".join(problems))

    db = Db(config)
    tag = stamp.lower().replace("t", "_").replace("z", "")
    clone_a, clone_b = f"parity_run_{tag}_a", f"parity_run_{tag}_b"
    servers, proxy, clones = [], None, []
    try:
        for name in (clone_a, clone_b):
            db.clone(name)
            clones.append(name)
        log(f"clones: {clone_a} {clone_b} (TEMPLATE {db.base})")

        routes = route_list(config, clone_a, run_dir)
        requests = corpus_mod.build(lambda q: db.rows(clone_a, q), dt.datetime.now(dt.timezone.utc).date())
        with open(os.path.join(run_dir, "corpus.json"), "w") as fh:
            json.dump(requests, fh, indent=1)
        exclusions = inventory.load_exclusions(os.path.join(HERE, "exclusions.json"))
        summary, gate_problems, public_get = inventory.gate(routes, requests, exclusions)
        log("inventory: " + " ".join(f"{k}={v}" for k, v in summary.items()) + f" corpus_requests={len(requests)}")
        if gate_problems:
            for p in gate_problems:
                log(f"inventory FAIL: {p}")
            print(f"parity: mode={mode} result=FAIL reason=inventory-gate problems={len(gate_problems)}")
            return 2
        if mode == "inventory":
            print(f"parity: mode=inventory result=PASS " + " ".join(f"{k}={v}" for k, v in summary.items()))
            return 0

        left = start_old("old-a", PORT_OLD, config, clone_a, run_dir)
        servers.append(left)
        if mode == "read":
            right = start_new("new", PORT_NEW, config, clone_b, run_dir)
            if right is None:
                print(f"parity: mode=read result=NOT-IMPLEMENTED side=new port={PORT_NEW} "
                      f"reason=no-release-binary(target/release/einundzwanzig-portal-rust) "
                      f"route_inventory_check=not-implemented public_get_routes={summary['public_get_routes']}")
                return 3
        else:
            right = start_old("old-b", PORT_OLD_B, config, clone_b, run_dir)
        servers.append(right)
        for s in servers:
            s.wait_ready()
        sides = [{"name": "left", "port": PORT_OLD, "db": clone_a},
                 {"name": "right", "port": right.port, "db": clone_b}]
        country_id = db.rows(clone_a, "select min(id) from countries")[0][0]
        try:
            preflight(db, sides, country_id)
        except HarnessError as exc:
            if mode == "read":
                print(f"parity: mode=read result=NOT-IMPLEMENTED side=new reason=preflight-failed ({exc})")
                return 3
            raise
        log("preflight: sentinel ok on both sides (each app reads its own clone)")

        docs = send(PORT_OLD, "GET", "/docs/api.json", {"Accept": "application/json"}, PREFLIGHT_IP)
        if docs["status"] != 200:
            raise HarnessError(f"inventory: live /docs/api.json on OLD returned {docs['status']}")
        scramble, scramble_problems = inventory.scramble_check(routes, json.loads(docs["body"]))
        summary.update(scramble)
        log("inventory (scramble): " + " ".join(f"{k}={v}" for k, v in scramble.items()))
        if scramble_problems:
            for p in scramble_problems:
                log(f"inventory FAIL: {p}")
            print(f"parity: mode={mode} result=FAIL reason=inventory-gate-scramble problems={len(scramble_problems)}")
            return 2
        for side in sides:
            db.reset_volatile(side["db"])

        right_port = right.port
        if mode == "mutation-probe":
            proxy = MutationProxy(PORT_PROXY, PORT_OLD_B).start()
            right_port = PORT_PROXY

        started = time.time()
        pairs = run_corpus(requests, PORT_OLD, right_port, args.workers, os.path.join(run_dir, "captures.jsonl"))
        elapsed = time.time() - started
        accepted = diff_mod.Accepted.load(os.path.join(HERE, "accepted.json"))
        report = diff_pairs(pairs, accepted)
        report["inventory"] = summary
        report["egress"] = facts
        report["env_keys_from_old_dotenv"] = dotenv_passthrough(config)
        report["normalizations"] = diff_mod.NORMALIZATIONS
        for s in servers:
            s.stop()
        report["egress_attempts_in_app_logs"] = count_egress_log_lines([s.log_path for s in servers])
        statuses = {}
        for _, _, _, l, _ in pairs:
            statuses[l["status"]] = statuses.get(l["status"], 0) + 1
        report["left_status_histogram"] = statuses

        throttled = sum(1 for _, _, _, l, r in pairs for c in (l, r) if c["status"] == 429)
        report["throttled_responses"] = throttled
        n_diff, n_req = len(report["differences"]), len(pairs)
        common = (f"requests={n_req} public_get_routes={summary['public_get_routes']} differences={n_diff} "
                  f"accepted={len(report['accepted'])} stale_accepted={len(report['stale_accepted'])} "
                  f"flagged={report['flagged']} info={len(report['info'])} throttled={throttled} "
                  f"egress_log_lines={report['egress_attempts_in_app_logs']} elapsed_s={elapsed:.0f}")
        if mode == "mutation-probe":
            planted = {(e["request"], e["where"], e["path"]) for e in proxy.ledger}
            reported = {(d["request"], d["where"], d["path"]) for d in report["differences"]}
            report["planted"] = proxy.ledger
            ok = len(proxy.ledger) == 4 and planted == reported and n_diff == 4 and throttled == 0
            kinds = ",".join(e["kind"] for e in proxy.ledger)
            line = (f"parity: mode=mutation-probe result={'PASS' if ok else 'FAIL'} planted={len(planted)} "
                    f"reported={len(reported)} matched={len(planted & reported)} missed={len(planted - reported)} "
                    f"unexpected={len(reported - planted)} kinds={kinds} {common}")
        else:
            # A 429 outside a throttle scenario means the harness itself tripped the
            # limiter; even a symmetric 429 pair compares "equal" and tests nothing.
            ok = (n_diff == 0 and n_req >= summary["public_get_routes"] and not report["stale_accepted"]
                  and throttled == 0)
            line = f"parity: mode={mode} result={'PASS' if ok else 'FAIL'} {common}"
        with open(os.path.join(run_dir, "report.json"), "w") as fh:
            json.dump(report, fh, indent=1, default=str)
        log(f"report: {os.path.join(run_dir, 'report.json')}")
        for d in report["differences"][:25]:
            log(f"diff {d['request']} {d['where']} {d['path']} {d['detail']}: {str(d['left'])[:80]} | {str(d['right'])[:80]}")
        print(line)
        return 0 if ok else 1
    finally:
        if proxy:
            proxy.stop()
        for s in servers:
            s.stop()
        if not args.keep:
            for name in clones:
                db.drop(name)


def main():
    parser = argparse.ArgumentParser(description="parity harness (inner part; use run.sh)")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--selftest", action="store_true")
    group.add_argument("--mutation-probe", action="store_true")
    group.add_argument("--inventory", action="store_true")
    group.add_argument("--read", action="store_true")
    parser.add_argument("--inner", action="store_true")
    parser.add_argument("--keep", action="store_true", help="keep the two clone databases")
    parser.add_argument("--workers", type=int, default=4)
    args = parser.parse_args()
    if not args.inner:
        print("start through tools/parity/run.sh", file=sys.stderr)
        return 2
    try:
        return inner(args)
    except HarnessError as exc:
        print(f"parity: result=ERROR {exc}")
        return 2


if __name__ == "__main__":
    sys.exit(main())
