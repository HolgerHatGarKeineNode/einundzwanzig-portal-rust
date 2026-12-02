"""Parity harness orchestrator. Start it through run.sh, never directly.

run.sh starts a host-side Postgres bridge (unix socket -> 127.0.0.1:5433) and
re-executes this file with --inner inside a fresh user + network + mount
namespace. Inside, the only interface is loopback, name resolution through
systemd-resolved's socket is masked, and the apps reach Postgres only through
the bridge. Modes, options and exit codes: README.md.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from lib import corpus as corpus_mod  # noqa: E402
from lib import inventory  # noqa: E402
from lib.accepted import Accepted  # noqa: E402
from lib.client import PREFLIGHT_IP, send  # noqa: E402
from lib.config import WORK, dotenv_passthrough, load_config  # noqa: E402
from lib.db import Db, clone_name, stale_clones  # noqa: E402
from lib.diff import NORMALIZATIONS  # noqa: E402
from lib.egress import count_egress_log_lines, egress_check  # noqa: E402
from lib.errors import HarnessError  # noqa: E402
from lib.mutation_proxy import MutationProxy  # noqa: E402
from lib.report import status_histogram, verdict  # noqa: E402
from lib.runner import diff_pairs, preflight, route_list, run_corpus, select_routes  # noqa: E402
from lib.servers import (DEFAULT_NEW_BINARY, PORT_NEW, PORT_OLD, PORT_OLD_B, PORT_PROXY,  # noqa: E402
                         start_new, start_old)


def log(msg):
    print(f"[parity] {msg}", file=sys.stderr, flush=True)


def log_problems(problems):
    for p in problems:
        log(f"inventory FAIL: {p}")


def check_scramble(routes, summary, mode):
    """Second inventory source, read live from OLD. Returns an exit code on failure, else None."""
    docs = send(PORT_OLD, "GET", "/docs/api.json", {"Accept": "application/json"}, PREFLIGHT_IP)
    if docs["status"] != 200:
        raise HarnessError(f"inventory: live /docs/api.json on OLD returned {docs['status']}")
    scramble, problems = inventory.scramble_check(routes, json.loads(docs["body"]))
    summary.update(scramble)
    log("inventory (scramble): " + " ".join(f"{k}={v}" for k, v in scramble.items()))
    if problems:
        log_problems(problems)
        print(f"parity: mode={mode} result=FAIL reason=inventory-gate-scramble problems={len(problems)}")
        return 2
    return None


def start_right(mode, config, clone_b, run_dir, new_binary, public_get_routes):
    """OLD-b for calibration modes, NEW for read. None (with the line printed) when NEW is missing."""
    if mode != "read":
        return start_old("old-b", PORT_OLD_B, config, clone_b, run_dir)
    right = start_new("new", PORT_NEW, config, clone_b, run_dir, new_binary)
    if right is None:
        print(f"parity: mode=read result=NOT-IMPLEMENTED side=new port={PORT_NEW} "
              f"reason=no-release-binary({new_binary}) "
              f"route_inventory_check=not-implemented public_get_routes={public_get_routes}")
    return right


def inner(args):
    config = load_config()
    stamp = dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    mode = "selftest" if args.selftest else "mutation-probe" if args.mutation_probe else "inventory" if args.inventory else "read"
    run_dir = os.path.join(WORK, "runs", f"{stamp}-{mode}")
    os.makedirs(run_dir, mode=0o700)
    os.makedirs(os.path.join(WORK, "home"), mode=0o700, exist_ok=True)

    facts, problems = egress_check()
    log("egress: " + " ".join(f"{k}={v}" for k, v in facts.items()))
    if problems:
        raise HarnessError("egress isolation violated: " + "; ".join(problems))

    db = Db(config)
    # A killed run (SIGKILL skips `finally`) leaves its clones behind; the age guard spares a running harness.
    for name in stale_clones(db.clone_names(), dt.datetime.now(dt.timezone.utc)):
        db.drop(name)
        log(f"dropped stale clone {name}")
    clone_a, clone_b = clone_name(stamp, "a"), clone_name(stamp, "b")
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
            log_problems(gate_problems)
            print(f"parity: mode={mode} result=FAIL reason=inventory-gate problems={len(gate_problems)}")
            return 2
        if mode == "inventory":
            print("parity: mode=inventory result=PASS " + " ".join(f"{k}={v}" for k, v in summary.items()))
            return 0
        only = None
        if args.only:
            globs = [g.strip() for g in args.only.split(",") if g.strip()]
            requests, selected_public_get = select_routes(requests, public_get, globs)
            only = {"globs": globs, "routes": len({r["route"] for r in requests}),
                    "requests": len(requests), "public_get_routes": len(selected_public_get)}
            log(f"--only: {only['routes']} routes, {only['requests']} corpus requests "
                f"(inventory totals above cover the full corpus)")

        left = start_old("old-a", PORT_OLD, config, clone_a, run_dir)
        servers.append(left)
        right = start_right(mode, config, clone_b, run_dir, args.new_binary, summary["public_get_routes"])
        if right is None:
            return 3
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

        failed = check_scramble(routes, summary, mode)
        if failed is not None:
            return failed
        for side in sides:
            db.reset_volatile(side["db"])

        right_port = right.port
        if mode == "mutation-probe":
            proxy = MutationProxy(PORT_PROXY, PORT_OLD_B).start()
            right_port = PORT_PROXY

        started = time.time()
        pairs = run_corpus(requests, PORT_OLD, right_port, args.workers, os.path.join(run_dir, "captures.jsonl"))
        elapsed = time.time() - started
        # Owner-approved deviations are OLD-vs-NEW facts. Calibration (OLD vs OLD) applies none,
        # so an accepted entry can never hide an instability or swallow a planted difference.
        accepted = Accepted.load(os.path.join(HERE, "accepted.json")) if mode == "read" else Accepted([])
        report = diff_pairs(pairs, accepted)
        report["inventory"] = summary
        report["only"] = only
        report["egress"] = facts
        report["env_keys_from_old_dotenv"] = dotenv_passthrough(config)
        report["normalizations"] = NORMALIZATIONS
        for s in servers:
            s.stop()
        report["egress_attempts_in_app_logs"] = count_egress_log_lines([s.log_path for s in servers])
        report["left_status_histogram"] = status_histogram(pairs)
        ok, line = verdict(mode, report, pairs, summary, elapsed, proxy.ledger if proxy else None, only)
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


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="parity harness (inner part; use run.sh)")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--selftest", action="store_true")
    group.add_argument("--mutation-probe", action="store_true")
    group.add_argument("--inventory", action="store_true")
    group.add_argument("--read", action="store_true")
    parser.add_argument("--inner", action="store_true")
    parser.add_argument("--keep", action="store_true", help="keep the two clone databases")
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--only", metavar="GLOBS",
                        help="comma-separated globs over the route URI (e.g. api/meetups,api/cities); "
                             "diff only those corpus requests, the inventory gate still runs on the full corpus")
    parser.add_argument("--new-binary", default=DEFAULT_NEW_BINARY,
                        help="NEW release binary for --read (default: target/release/einundzwanzig-portal-rust)")
    args = parser.parse_args(argv)
    # run.sh keeps the caller's cwd; NEW itself starts with cwd=NEW_ROOT, so resolve here.
    args.new_binary = os.path.abspath(args.new_binary)
    return args


def main():
    args = parse_args()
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
