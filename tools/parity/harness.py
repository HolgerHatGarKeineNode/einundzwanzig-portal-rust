"""Parity harness orchestrator. Start it through run.sh, never directly.

run.sh starts a host-side Postgres bridge (unix socket -> 127.0.0.1:5433) and
re-executes this file with --inner inside a fresh user + network + mount
namespace. Inside, the only interface is loopback, name resolution through
systemd-resolved's socket is masked, and the apps reach Postgres only through
the bridge. The left side is always the pinned reference bundle (lib/reference.py),
the right side the candidate or, in the calibration modes, the reference again.
Modes, options and exit codes: README.md.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import secrets
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from lib import reference as reference_mod  # noqa: E402
from lib import rotation  # noqa: E402
from lib import semantic  # noqa: E402
from lib import storage_roots  # noqa: E402
from lib import corpus as corpus_mod  # noqa: E402
from lib import images  # noqa: E402
from lib import inventory  # noqa: E402
from lib import sanctum  # noqa: E402
from lib import schema  # noqa: E402
from lib import sinks  # noqa: E402
from lib import write as write_mod  # noqa: E402
from lib import write_inventory  # noqa: E402
from lib import write_scenarios  # noqa: E402
from lib.accepted import Accepted, WriteAccepted  # noqa: E402
from lib.client import PREFLIGHT_IP, send  # noqa: E402
from lib.config import NEW_ROOT, WORK, app_setting_names, default_new_binary, load_config, new_root  # noqa: E402
from lib.db import Db, clone_name, stale_clones  # noqa: E402
from lib.diff import NORMALIZATIONS  # noqa: E402
from lib.egress import count_egress_log_lines, egress_check  # noqa: E402
from lib.errors import HarnessError  # noqa: E402
from lib.mutation_proxy import MutationProxy  # noqa: E402
from lib.report import status_histogram, verdict  # noqa: E402
from lib.runner import diff_pairs, preflight, route_list, run_corpus, select_routes  # noqa: E402
from lib.servers import PORT_CAND, PORT_PROXY, PORT_REF, PORT_REF_B, migrate, runnable, start_app  # noqa: E402

SCHEMA_MODES = ("schema", "schema-selftest", "schema-mutation-probe")
WRITE_MODES = ("write", "write-selftest", "write-mutation-probe", "write-inventory")
# Modes whose right side is the candidate; every other mode compares the reference with itself.
CANDIDATE_MODES = ("read", "inventory", "schema", "compat-sanctum", "write", "write-inventory")
# The write mutation probe plants into the reference scenario: a meetup event created through the API.
WRITE_PROBE_SCENARIO = "meetup-events:store"


def log(msg):
    print(f"[parity] {msg}", file=sys.stderr, flush=True)


def log_problems(problems):
    for p in problems:
        log(f"inventory FAIL: {p}")


class Run:
    """What every mode shares: config, database, the two apps, the run directory and the summary suffix."""

    def __init__(self, args, config, db, stamp, run_dir, mode, ref):
        self.args, self.config, self.db, self.stamp, self.run_dir, self.mode = args, config, db, stamp, run_dir, mode
        self.ref = ref
        self.reference = {"name": "reference", "binary": ref["binary"], "tree": ref["tree"]}
        self.candidate = {"name": "candidate", "binary": args.new_binary, "tree": new_root(config)}
        self.right = self.candidate if mode in CANDIDATE_MODES else self.reference
        self.right_port, self.right_label = ((PORT_CAND, "candidate") if self.right is self.candidate
                                             else (PORT_REF_B, "reference-b"))

    def emit(self, line):
        """The one summary line, naming the reference it was measured against."""
        print(f"{line} reference={self.ref['short_sha']}")

    def report_header(self):
        return {"reference": {k: self.ref[k] for k in ("git_sha", "binary_sha256", "tree")},
                "candidate": {"binary": self.candidate["binary"], "tree": self.candidate["tree"]},
                "right": self.right["name"]}

    def start(self, app, name, port, database, extra_env=None):
        """`app` serving `port` on `database` from a fresh base directory; None when its binary is missing."""
        base, _root, env = storage_roots.app_base(self.run_dir, name, app["tree"])
        return start_app(name, port, self.config, database, self.run_dir, app["binary"], base, {**env, **(extra_env or {})})

    def start_pair(self, servers, clone_a, clone_b, extra_env=None):
        """The reference on `clone_a` and the right side on `clone_b`, ready and preflighted. Each server joins
        `servers` as it starts, so the caller's cleanup stops it. Returns the two sides."""
        for app, name, port, database in ((self.reference, "reference", PORT_REF, clone_a),
                                          (self.right, self.right_label, self.right_port, clone_b)):
            server = self.start(app, name, port, database, extra_env)
            if server is None:
                raise HarnessError(f"{name}: binary not runnable ({app['binary']})")
            servers.append(server)
        for s in servers:
            s.wait_ready()
        sides = [{"name": "left", "port": PORT_REF, "db": clone_a},
                 {"name": "right", "port": self.right_port, "db": clone_b}]
        preflight(self.db, sides, self.db.rows(clone_a, "select min(id) from countries")[0][0])
        return sides

    def missing_candidate(self):
        """The NOT-IMPLEMENTED line when the right side is the candidate and its binary is missing, else None."""
        if self.right is self.candidate and not runnable(self.candidate["binary"]):
            return (f"parity: mode={self.mode} result=NOT-IMPLEMENTED side=candidate "
                    f"reason=no-release-binary({self.candidate['binary']})")
        return None

    def write_report(self, report):
        path = os.path.join(self.run_dir, "report.json")
        with open(path, "w") as fh:
            json.dump({**self.report_header(), **report}, fh, indent=1, default=str)
        log(f"report: {path}")


def check_scramble(run, routes, summary, port, name):
    """Second inventory source, the live OpenAPI document of the side whose route list the gate read (the right
    side). Returns an exit code on failure."""
    docs = send(port, "GET", "/docs/api.json", {"Accept": "application/json"}, PREFLIGHT_IP)
    if docs["status"] != 200:
        raise HarnessError(f"inventory: live /docs/api.json on the {name} returned {docs['status']}")
    scramble, problems = inventory.scramble_check(routes, json.loads(docs["body"]))
    summary.update(scramble)
    log("inventory (scramble): " + " ".join(f"{k}={v}" for k, v in scramble.items()))
    if problems:
        log_problems(problems)
        run.emit(f"parity: mode={run.mode} result=FAIL reason=inventory-gate-scramble problems={len(problems)}")
        return 2
    return None


def mode_of(args):
    for mode in ("selftest", "mutation-probe", "inventory", "schema", "schema-selftest", "schema-mutation-probe",
                 *WRITE_MODES):
        if getattr(args, mode.replace("-", "_")):
            return mode
    return args.scenario or "read"


def inner(args):
    config = load_config()
    if args.set_reference:
        manifest = reference_mod.promote(args.set_reference, args.reference_sha, config["PARITY_REFERENCE_DIR"], log)
        print(f"parity: mode=set-reference result=PASS reference={manifest['git_sha'][:7]} "
              f"binary_sha256={manifest['binary_sha256'][:12]}")
        return 0
    if args.reference_sha:
        raise HarnessError("--reference-sha only applies to --set-reference")
    ref = reference_mod.load(config["PARITY_REFERENCE_DIR"])
    if args.new_binary is None:
        args.new_binary = default_new_binary(config)
    stamp = dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    mode = mode_of(args)
    keep = rotation.keep_count(os.environ.get("PARITY_KEEP_RUNS") or config.get("PARITY_KEEP_RUNS"))
    deleted, saved = rotation.rotate(os.path.join(WORK, "runs"), keep)
    if deleted or saved:
        log(f"runs rotation: keep={keep} per mode, deleted={deleted} gzip_saved_mb={saved // 2**20}")
    run_dir = os.path.join(WORK, "runs", f"{stamp}-{mode}")
    os.makedirs(run_dir, mode=0o700)
    os.makedirs(os.path.join(WORK, "home"), mode=0o700, exist_ok=True)
    log(f"reference: {ref['git_sha'][:12]} binary sha256 {ref['binary_sha256'][:12]} ({ref['tree']})")

    facts, problems = egress_check()
    log("egress: " + " ".join(f"{k}={v}" for k, v in facts.items()))
    if problems:
        raise HarnessError("egress isolation violated: " + "; ".join(problems))

    db = Db(config)
    # A killed run (SIGKILL skips `finally`) leaves its clones behind; the age guard spares a running harness.
    for name in stale_clones(db.clone_names(), dt.datetime.now(dt.timezone.utc)):
        db.drop(name)
        log(f"dropped stale clone {name}")
    run = Run(args, config, db, stamp, run_dir, mode, ref)
    missing = run.missing_candidate()
    if missing:
        run.emit(missing)
        return 3
    if mode in SCHEMA_MODES:
        return schema_run(run)
    if mode in WRITE_MODES:
        return write_run(run)
    if args.scope:
        raise HarnessError("--scope only applies to --write, --write-selftest and --write-inventory")
    if args.ids:
        raise HarnessError("--ids applies to the write modes, with --scope")
    if mode == "compat-sanctum":
        return sanctum_run(run)
    return corpus_run(run, facts)


def bitfest_sample(root):
    """index.html and the first file (by name) of each extension under public/bitfest: the asset names are
    content-hashed, so a hand-kept list would go stale with the next build of the deck."""
    if not os.path.isdir(root):
        return []
    files = sorted(os.path.relpath(os.path.join(d, f), root) for d, _, fs in os.walk(root) for f in fs)
    by_ext = {}
    for name in files:
        by_ext.setdefault(os.path.splitext(name)[1], name)
    return sorted(set(by_ext.values()) | ({"index.html"} & set(files)))


def prepare_run_env(run):
    """Run-scoped inputs both apps share: the Verein gate token and the image fixtures.

    The token is random per run and only valid for this run's two app processes. The fixtures go into the
    run directory, which both apps read as their image source root (IMAGE_SOURCE_ROOT)."""
    token = "parity-gate-" + secrets.token_hex(16)
    source_root = os.path.join(run.run_dir, "image-source")
    source_dir = os.path.join(source_root, images.FIXTURE_PREFIX + run.stamp)
    names = list(images.FIXTURE_NAMES) if run.mode == "inventory" else images.write_fixtures(source_dir)
    flag_dir = os.path.join(run.reference["tree"], "public", "vendor", "blade-flags")
    extras = {"gate_token": token, "image_fixtures": [f"{os.path.basename(source_dir)}/{n}" for n in names],
              "flag_files": set(os.listdir(flag_dir)) if os.path.isdir(flag_dir) else set(),
              "bitfest_files": bitfest_sample(storage_roots.BITFEST)}
    return extras, {"VEREIN_GATE_TOKEN": token, "IMAGE_SOURCE_ROOT": source_root}


def corpus_run(run, facts):
    mode, db, args = run.mode, run.db, run.args
    clone_a, clone_b = clone_name(run.stamp, "a"), clone_name(run.stamp, "b")
    servers, proxy, clones = [], None, []
    try:
        for name in (clone_a, clone_b):
            db.clone(name)
            clones.append(name)
        log(f"clones: {clone_a} {clone_b} (TEMPLATE {db.base})")

        routes = route_list(run.right["binary"], run.config, clone_a, run.run_dir)
        extras, run_env = prepare_run_env(run)
        requests = corpus_mod.build(lambda q: db.rows(clone_a, q), dt.datetime.now(dt.timezone.utc).date(), extras)
        with open(os.path.join(run.run_dir, "corpus.json"), "w") as fh:
            json.dump(requests, fh, indent=1)
        exclusions = inventory.load_exclusions(os.path.join(HERE, "exclusions.json"))
        summary, gate_problems, public_get = inventory.gate(routes, requests, exclusions)
        covered = {r["route"] for r in requests}
        required = [k for k in public_get if k in covered]
        log(f"inventory of the {run.right['name']}: " + " ".join(f"{k}={v}" for k, v in summary.items())
            + f" corpus_requests={len(requests)}")
        if gate_problems:
            log_problems(gate_problems)
            run.emit(f"parity: mode={mode} result=FAIL reason=inventory-gate problems={len(gate_problems)}")
            return 2
        if mode == "inventory":
            run.emit("parity: mode=inventory result=PASS " + " ".join(f"{k}={v}" for k, v in summary.items()))
            return 0
        only = None
        if args.only:
            globs = [g.strip() for g in args.only.split(",") if g.strip()]
            requests, selected_public_get = select_routes(requests, public_get, globs)
            required = [k for k in selected_public_get if k in covered]
            only = {"globs": globs, "routes": len({r["route"] for r in requests}),
                    "requests": len(requests), "public_get_routes": len(selected_public_get)}
            log(f"--only: {only['routes']} routes, {only['requests']} corpus requests "
                f"(inventory totals above cover the full corpus)")

        sides = run.start_pair(servers, clone_a, clone_b, run_env)
        log("preflight: sentinel ok on both sides (each app reads its own clone)")

        failed = check_scramble(run, routes, summary, run.right_port, run.right_label)
        if failed is not None:
            return failed
        for side in sides:
            db.reset_volatile(side["db"])

        right_port = run.right_port
        if mode == "mutation-probe":
            proxy = MutationProxy(PORT_PROXY, PORT_REF_B).start()
            right_port = PORT_PROXY

        started = time.time()
        pairs = run_corpus(requests, PORT_REF, right_port, args.workers, os.path.join(run.run_dir, "captures.jsonl"))
        elapsed = time.time() - started
        # Owner-approved deviations of the candidate from the reference. Calibration (reference vs reference)
        # applies none, so an accepted entry can never hide an instability or swallow a planted difference.
        accepted = Accepted.load(os.path.join(HERE, "accepted.json")) if mode == "read" else Accepted([])
        report = diff_pairs(pairs, accepted)
        report["inventory"] = summary
        report["only"] = only
        report["egress"] = facts
        report["app_settings_from_parity_env"] = app_setting_names(run.config)
        report["normalizations"] = NORMALIZATIONS
        for s in servers:
            s.stop()
        report["egress_attempts_in_app_logs"] = count_egress_log_lines([s.log_path for s in servers])
        report["left_status_histogram"] = status_histogram(pairs)
        ok, line = verdict(mode, report, pairs, summary, elapsed, proxy.ledger if proxy else None, only, required)
        run.write_report(report)
        for d in report["differences"][:25]:
            log(f"diff {d['request']} {d['where']} {d['path']} {d['detail']}: {str(d['left'])[:80]} | {str(d['right'])[:80]}")
        run.emit(line)
        return 0 if ok else 1
    finally:
        if proxy:
            proxy.stop()
        for s in servers:
            s.stop()
        if not args.keep:
            for name in clones:
                db.drop(name)


def migrated_clone(run, name, app):
    """A bare base clone `app` migrated, as a deploy of `app` migrates production. Returns None, or the
    failure line."""
    run.db.clone(name, fixtures=False)
    outcome = migrate(run.config, name, run.run_dir, app["binary"], f"{name}-migrate.log")
    if outcome is None:
        return f"reason=binary-not-runnable({app['binary']})"
    code, migrate_log = outcome
    log(f"{name}: TEMPLATE {run.db.base}, then `migrate --force` of the {app['name']} (exit {code}, log {migrate_log})")
    return None if code == 0 else f"reason=migrate-failed side={app['name']} exit={code} log={migrate_log}"


def schema_run(run):
    """Reference vs candidate (or reference again), each a base clone its own binary migrated."""
    mode, db = run.mode, run.db
    left_db, right_db = clone_name(run.stamp, "a"), clone_name(run.stamp, "b")
    created = []
    try:
        for name, app in ((left_db, run.reference), (right_db, run.right)):
            created.append(name)
            failure = migrated_clone(run, name, app)
            if failure:
                run.emit(f"parity: mode={mode} result=FAIL {failure}")
                return 1

        entries = schema.load_exclusions(os.path.join(HERE, "schema-exclusions.json"))
        plan = []
        if mode == "schema-mutation-probe":
            plan = schema.plan_mutations(schema.snapshot(db, right_db), {e["table"] for e in entries})
            for m in plan:
                db.execute(right_db, m["sql"])
                log(f"planted {m['kind']}: {m['sql']}")
        left, right = schema.snapshot(db, left_db), schema.snapshot(db, right_db)
        # Calibration compares the reference with itself; exclusions are candidate facts and stay out of it.
        excluded, excl_rows, excl_problems = (schema.resolve_exclusions(left, right, entries) if mode == "schema"
                                              else (set(), [], []))
        differences, skipped = schema.diff_snapshots(left, right, excluded)
        differences = excl_problems + differences
        counts = {side: {cls: len(objs) for cls, objs in snap.items()} for side, snap in (("left", left), ("right", right))}
        report = {"mode": mode, "left": left_db, "right_db": right_db, "differences": differences,
                  "classes": schema.classes_summary(differences), "excluded": excl_rows, "excluded_objects": skipped,
                  "unexercised_exclusions": [r for r in excl_rows if not r["present_on"]],
                  "object_counts": counts, "normalizations": schema.NORMALIZATIONS, "planted": plan}
        for side, snap in (("left", left), ("right", right)):
            with open(os.path.join(run.run_dir, f"schema-{side}.json"), "w") as fh:
                json.dump(snap, fh, indent=1, default=str)
        common = (f"differences={len(differences)} tables_left={counts['left']['table']} "
                  f"tables_right={counts['right']['table']} excluded_tables={len(excluded)} "
                  f"excluded_objects={skipped} unexercised_exclusions={len(report['unexercised_exclusions'])}")
        if mode == "schema-mutation-probe":
            planted = {e for m in plan for e in m["expect"]}
            reported = {schema.identity(d) for d in differences}
            ok = planted == reported and len(differences) == len(planted) and bool(planted)
            line = (f"parity: mode={mode} result={'PASS' if ok else 'FAIL'} mutations={len(plan)} "
                    f"planted={len(planted)} reported={len(reported)} matched={len(planted & reported)} "
                    f"missed={len(planted - reported)} unexpected={len(reported - planted)} {common}")
            report["missed"] = sorted(planted - reported)
            report["unexpected"] = sorted(reported - planted)
        else:
            ok = not differences
            classes = ",".join(f"{k}={v}" for k, v in sorted(report["classes"].items()))
            line = f"parity: mode={mode} result={'PASS' if ok else 'FAIL'} {common}" + (f" classes={classes}" if classes else "")
        run.write_report(report)
        for d in differences[:25]:
            log(f"diff {d['class']} {d['object']} {d['kind']} {d['property'] or ''}: "
                f"{str(d['left'])[:80]} | {str(d['right'])[:80]}")
        run.emit(line)
        return 0 if ok else 1
    finally:
        if not run.args.keep:
            for name in created:
                db.drop(name)


def sanctum_run(run):
    """compat-sanctum: tokens minted the way the PHP portal minted them, against the reference and the candidate."""
    db, args = run.db, run.args
    clone_a, clone_b = clone_name(run.stamp, "a"), clone_name(run.stamp, "b")
    servers, clones = [], []
    try:
        for name in (clone_a, clone_b):
            db.clone(name)
            clones.append(name)
        log(f"clones: {clone_a} {clone_b} (TEMPLATE {db.base})")
        sides = run.start_pair(servers, clone_a, clone_b)

        one = lambda q: db.rows(clone_a, q)[0][0]
        user, other_user = [r[0] for r in db.rows(clone_a, "select id from users order by id limit 2")]
        tokens = sanctum.plan_tokens(int(one("select coalesce(max(id), 0) + 1 from personal_access_tokens")),
                                     user, other_user, one("select min(id) from lecturers"),
                                     int(one("select max(id) + 1000 from users")))
        for side in sides:
            db.execute(side["db"], sanctum.mint_sql(tokens))
        log(f"minted {len(tokens)} tokens in both clones for users {user}, {other_user} "
            f"(ids {min(t['id'] for t in tokens.values())}..{max(t['id'] for t in tokens.values())}; plaintext never logged)")
        requests = sanctum.requests_for(sanctum.cases(tokens, user, other_user))

        started = time.time()
        pairs = run_corpus(requests, PORT_REF, PORT_CAND, args.workers, os.path.join(run.run_dir, "captures.jsonl"))
        elapsed = time.time() - started
        report = diff_pairs(pairs, Accepted.load(os.path.join(HERE, "accepted.json")))
        calibration = sanctum.calibration_failures(pairs)
        db_diffs = sanctum.db_differences(tokens, sanctum.last_used_rows(db, clone_a, tokens),
                                          sanctum.last_used_rows(db, clone_b, tokens))
        for s in servers:
            s.stop()
        report.update({"cases": [{"request": r["id"], "expect_status": r["expect_status"],
                                  "expect_user": r["expect_user"]} for r in requests],
                       "calibration_failures": calibration, "db_differences": db_diffs,
                       "statuses": {rid: [l["status"], r["status"]] for _, rid, _, l, r in pairs},
                       "normalizations": NORMALIZATIONS,
                       "egress_attempts_in_app_logs": count_egress_log_lines([s.log_path for s in servers])})
        ok, line = sanctum.verdict_line(report, pairs, calibration, db_diffs, elapsed)
        run.write_report(report)
        for c in calibration:
            log(f"calibration FAIL {c}")
        # /api/user answers with personal data (decrypted email): values stay in report.json, never on stderr.
        for d in report["differences"][:25]:
            values = "" if d["where"] == "body" else f": {d['left']} | {d['right']}"
            log(f"diff {d['request']} {d['where']} {d['path']} {d['detail']}{values}")
        for d in db_diffs:
            log(f"diff {d}")
        run.emit(line)
        return 0 if ok else 1
    finally:
        for s in servers:
            s.stop()
        if not args.keep:
            for name in clones:
                db.drop(name)


def write_gate(run, plan_db):
    """Write-inventory gate on the right side's live route list. Returns (summary, problems, scenarios, ctx,
    inventory, routes)."""
    db = run.db
    routes = route_list(run.right["binary"], run.config, plan_db, run.run_dir)
    inventory_doc = write_inventory.load(os.path.join(HERE, "write-inventory.json"))
    one = lambda q: (db.rows(plan_db, q) or [[None]])[0][0]
    ctx = write_scenarios.plan_context(one, lambda q: db.rows(plan_db, q))
    ctx["board_npub"] = write_scenarios.board_npub(NEW_ROOT)
    ctx["tag_editor_npub"] = write_scenarios.board_npub(NEW_ROOT, write_scenarios.TAG_EDITORS)
    scenario_list = write_scenarios.scenarios(ctx)
    summary, problems, _ops = write_inventory.gate(routes, inventory_doc, write_scenarios.covers(scenario_list))
    ids = [s["id"] for s in scenario_list]
    problems += [f"duplicate scenario id {i}" for i in sorted({i for i in ids if ids.count(i) > 1})]
    problems += [f"scenario {s['id']} has unknown domain {s['domain']}" for s in scenario_list
                 if s["domain"] not in inventory_doc["domains"]]
    problems += semantic.mapping_problems(scenario_list, semantic.load_mapping(HERE))
    return summary, problems, scenario_list, ctx, inventory_doc, routes


def select_scenarios(run, scenario_list, inventory_doc, summary):
    """The scenarios --scope/--ids (or the mutation probe) choose; None when the selection is empty (line printed)."""
    args, mode = run.args, run.mode
    if args.ids and (not args.scope or mode == "write-mutation-probe"):
        raise HarnessError("--ids needs --scope and runs the chosen scenarios only in --write and --write-selftest")
    if mode == "write-mutation-probe":
        return [s for s in scenario_list if s["id"] == WRITE_PROBE_SCENARIO]
    if not args.scope:
        return scenario_list
    scopes = [d.strip() for d in args.scope.split(",") if d.strip()]
    unknown = [d for d in scopes if d not in inventory_doc["domains"]]
    if unknown:
        raise HarnessError(f"--scope {','.join(unknown)}: unknown domain (write-inventory.json domains: "
                           f"{', '.join(inventory_doc['domains'])})")
    scenario_list = [s for s in scenario_list if s["domain"] in scopes]
    if args.ids:
        wanted = {i.strip() for i in args.ids.split(",") if i.strip()}
        missing = sorted(wanted - {s["id"] for s in scenario_list})
        if missing:
            raise HarnessError(f"--ids {','.join(missing)}: no such scenario in --scope {args.scope}")
        scenario_list = [s for s in scenario_list if s["id"] in wanted]
    if not scenario_list:
        ops = sum(summary["per_domain"].get(d, {}).get("operations", 0) for d in scopes)
        run.emit(f"parity: mode={mode} result=ERROR reason=no-scenarios-for-domain scope={args.scope} "
                 f"inventory_operations={ops}")
        return None
    return scenario_list


def write_run(run):
    mode, db, args, config = run.mode, run.db, run.args, run.config
    plan_db = clone_name(run.stamp, "a")
    broadcast = webhook = nominatim = None
    created = []
    try:
        db.clone(plan_db)
        created.append(plan_db)
        summary, problems, scenario_list, ctx, inventory_doc, routes = write_gate(run, plan_db)
        log("write inventory: " + " ".join(f"{k}={v}" for k, v in summary.items() if k != "per_domain"))
        for domain, d in summary["per_domain"].items():
            log(f"write inventory: domain={domain} " + " ".join(f"{k}={v}" for k, v in d.items()))
        if problems:
            log_problems(problems)
            run.emit(f"parity: mode={mode} result=FAIL reason=write-inventory-gate problems={len(problems)}")
            return 2
        if mode == "write-inventory":
            run.write_report({"mode": mode, "summary": summary, "scenarios": [s["id"] for s in scenario_list]})
            run.emit(f"parity: mode=write-inventory result=PASS scenarios={len(scenario_list)} "
                     + " ".join(f"{k}={v}" for k, v in summary.items() if k != "per_domain"))
            return 0
        # Applied in --write only, as `entries` are in --read only; an entry naming no scenario is a typo.
        write_accepted = WriteAccepted.load(os.path.join(HERE, "accepted.json")) if mode == "write" else None
        if write_accepted:
            unknown = sorted({e["scenario"] for e in write_accepted.entries} - {s["id"] for s in scenario_list})
            if unknown:
                raise HarnessError(f"accepted.json write_entries name unknown scenarios: {', '.join(unknown)}")
        scenario_list = select_scenarios(run, scenario_list, inventory_doc, summary)
        if scenario_list is None:
            return 2
        mapping = semantic.load_mapping(HERE)
        not_implemented = {}
        patterns = write_mod.parse_routes(routes)
        for s in scenario_list:
            missing = write_mod.missing_routes(write_scenarios.step_requests(s), patterns)
            if missing:
                not_implemented[s["id"]] = f"the {run.right['name']} has no route for " + ", ".join(sorted(set(missing)))
            elif semantic.not_implemented_reason(s, mapping):
                not_implemented[s["id"]] = semantic.not_implemented_reason(s, mapping)

        secret = "parity-webhook-" + secrets.token_hex(16)
        tokens = write_scenarios.mint_tokens(ctx)
        sinks.add_sink_address()
        ca, cert, key = sinks.write_tls_files(os.path.join(run.run_dir, "tls"))
        ca_env = {"SSL_CERT_FILE": ca}
        broadcast = sinks.BroadcastSink().start()
        webhook = sinks.WebhookSink(cert, key).start()
        nominatim = sinks.NominatimStub().start()
        fixtures = write_scenarios.fixture_sql(ctx, tokens, webhook.url(ctx["subscription"]),
                                               write_scenarios.encrypted_subscription_secret(secret, config["APP_KEY"]))
        log(f"write fixtures: users owner={ctx['owner']} stranger={ctx['stranger']} revoker={ctx['revoker']} "
            f"meetup={ctx['meetup']} event={ctx['event']} subscription={ctx['subscription']} "
            f"tokens={min(t['id'] for t in tokens.values())}..{max(t['id'] for t in tokens.values())} (plaintext never logged)")
        write = write_mod.WriteRun(config, db, run.stamp, run.run_dir, {"left": run.reference, "right": run.right},
                                   fixtures, tokens, secret, broadcast, webhook, log, keep=args.keep)
        write.mapping = mapping
        write.nominatim = nominatim
        started = time.time()
        results = []
        for index, scenario in enumerate(scenario_list, start=1):
            if scenario["id"] in not_implemented:
                results.append({"id": scenario["id"], "domain": scenario["domain"], "status": "NOT-IMPLEMENTED",
                                "reason": not_implemented[scenario["id"]], "differences": [], "calibration_failures": []})
                log(f"scenario {scenario['id']}: NOT-IMPLEMENTED ({not_implemented[scenario['id']]})")
                continue
            plant = write_mod.plant_mutations if mode == "write-mutation-probe" else None
            results.append(run_one_scenario(write, index, scenario, ca_env, plant, write_accepted))
        elapsed = time.time() - started
        return write_verdict(run, results, summary, elapsed, write_accepted)
    finally:
        if broadcast:
            broadcast.stop()
        if webhook:
            webhook.stop()
        if nominatim:
            nominatim.stop()
        if not args.keep:
            for name in created:
                db.drop(name)


def run_one_scenario(write, index, scenario, ca_env, plant, write_accepted=None):
    result = write.run(index, scenario, ca_env, plant)
    if write_accepted:
        write_accepted.apply(result)
    eff = result["side_effects"]
    log(f"scenario {scenario['id']}: {result['status']} differences={len(result['differences'])} "
        f"accepted={len(result.get('accepted', []))} "
        f"calibration_failures={len(result['calibration_failures'])} statuses={result['statuses']} "
        f"broadcasts={eff['left']['broadcasts']}/{eff['right']['broadcasts']} "
        f"webhooks={eff['left']['webhooks']}/{eff['right']['webhooks']} touched={result['facts']['touched']['left']}")
    for c in result["calibration_failures"]:
        log(f"  calibration FAIL {c}")
    # Values stay in report.json: DB rows and payloads carry personal data of the dump.
    for d in result["differences"][:25]:
        log(f"  diff {d['where']} {d.get('kind', '')} {d.get('key', '')} {d.get('column', '') or d.get('path', '')}")
    return result


def write_verdict(run, results, summary, elapsed, write_accepted=None):
    mode = run.mode
    count = lambda status: sum(1 for r in results if r["status"] == status)
    diffs = [d for r in results for d in r["differences"]]
    by = lambda prefix: sum(1 for d in diffs if d["where"].startswith(prefix))
    calib = sum(len(r["calibration_failures"]) for r in results)
    report = {"mode": mode, "inventory": summary, "scenarios": results, "normalizations": write_mod.NORMALIZATIONS}
    common = (f"scenarios={len(results)} passed={count('PASS')} failed={count('FAIL')} "
              f"not_implemented={count('NOT-IMPLEMENTED')} differences={len(diffs)} response_differences={by('response:')} "
              f"db_differences={by('db:')} side_effect_differences={by('broadcast') + by('webhook') + by('queue:')} "
              f"calibration_failures={calib}")
    if mode == "write-mutation-probe":
        probe = write_mod.probe_verdict(results[0])
        report["probe"] = probe
        ok = probe["ok"]
        line = (f"parity: mode={mode} result={'PASS' if ok else 'FAIL'} planted={len(probe['planted'])} "
                f"reported={len(probe['reported'])} missed={len(probe['missed'])} unexpected={len(probe['unexpected'])} "
                f"control_reported={len(probe['control_reported'])} calibration_failures={calib} elapsed_s={elapsed:.0f}")
        for m in probe["missed"]:
            log(f"probe MISSED {m}")
        for u in probe["unexpected"]:
            log(f"probe UNEXPECTED {u}")
        code = 0 if ok else 1
    else:
        failed, ni = count("FAIL"), count("NOT-IMPLEMENTED")
        if mode == "write-selftest":
            result = "PASS" if not failed and not ni and results else "FAIL"
            code = 0 if result == "PASS" else 1
        else:
            stale = write_accepted.stale() if write_accepted else []
            result = "FAIL" if failed or stale else ("NOT-IMPLEMENTED" if ni else "PASS")
            code = 1 if failed or stale else (3 if ni else 0)
            if write_accepted:
                report["stale_accepted"], report["unexercised_accepted"] = stale, write_accepted.unexercised()
                common += (f" accepted={sum(len(r.get('accepted', [])) for r in results)} stale_accepted={len(stale)}"
                           f" unexercised_accepted={len(report['unexercised_accepted'])}")
                for entry in stale:
                    log(f"stale accepted write entry: {entry['scenario']} {entry.get('step', '')} {entry['where']}")
        line = f"parity: mode={mode} result={result} {common} elapsed_s={elapsed:.0f}"
    run.write_report(report)
    run.emit(line)
    return code


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="parity harness (inner part; use run.sh)")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--selftest", action="store_true", help="reference vs reference; passes with 0 differences")
    group.add_argument("--mutation-probe", action="store_true")
    group.add_argument("--inventory", action="store_true")
    group.add_argument("--read", action="store_true")
    group.add_argument("--schema", action="store_true", help="base clone migrated by the reference vs by the candidate")
    group.add_argument("--schema-selftest", action="store_true", help="reference-migrated vs reference-migrated; passes with 0")
    group.add_argument("--schema-mutation-probe", action="store_true",
                       help="reference-migrated vs the same with planted schema mutations; passes when exactly those are reported")
    group.add_argument("--scenario", choices=["compat-sanctum"], help="compatibility scenario reference vs candidate")
    group.add_argument("--write", action="store_true",
                       help="write scenarios reference vs candidate: responses, DB state, side effects")
    group.add_argument("--write-selftest", action="store_true", help="write scenarios reference vs reference; passes with 0 differences")
    group.add_argument("--write-mutation-probe", action="store_true",
                       help="probe write scenario reference vs reference with planted differences; passes when exactly those are reported")
    group.add_argument("--write-inventory", action="store_true", help="write-inventory gate only")
    group.add_argument("--set-reference", metavar="DIR",
                       help="pin the release bundle in DIR as the reference (copied into PARITY_REFERENCE_DIR)")
    parser.add_argument("--reference-sha", metavar="SHA",
                        help="with --set-reference: the commit the bundle was built from (else DIR/REVISION)")
    parser.add_argument("--scope", metavar="DOMAIN", help="write modes: run only the scenarios of these domains (comma-separated)")
    parser.add_argument("--ids", metavar="ID", help="write modes, with --scope: only these scenario ids (comma-separated), for iterating")
    parser.add_argument("--inner", action="store_true")
    parser.add_argument("--keep", action="store_true", help="keep the clone databases")
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--only", metavar="GLOBS",
                        help="comma-separated globs over the route URI (e.g. api/meetups,api/cities); "
                             "diff only those corpus requests, the inventory gate still runs on the full corpus")
    parser.add_argument("--new-binary", default=None,
                        help="candidate release binary (default: <PARITY_NEW_ROOT>/target/release/einundzwanzig-portal-rust)")
    args = parser.parse_args(argv)
    # run.sh keeps the caller's cwd; the apps start in their own base directories, so resolve here.
    if args.new_binary is not None:
        args.new_binary = os.path.abspath(args.new_binary)
    if args.set_reference is not None:
        args.set_reference = os.path.abspath(args.set_reference)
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
