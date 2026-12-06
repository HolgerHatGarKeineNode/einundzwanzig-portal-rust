"""One corpus run: the candidate's route list, clone preflight, left/right exchanges, diff of the pairs."""

from __future__ import annotations

import concurrent.futures as cf
import fnmatch
import json
import os
import subprocess
import uuid

from . import diff as diff_mod
from .client import PREFLIGHT_IP, encode_capture, next_source_ip, send
from .errors import HarnessError
from .servers import empty_cwd, new_env


def route_list(binary, config, database, run_dir):
    """The app's `route:list --json` (entries: methods, uri, middleware, ...), kept in the run directory."""
    try:
        proc = subprocess.run([binary, "route:list", "--json"], cwd=empty_cwd(run_dir), env=new_env(config, database),
                              capture_output=True, text=True, timeout=120)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise HarnessError(f"route:list of {binary} failed: {exc}") from None
    if proc.returncode != 0:
        raise HarnessError(f"route:list of {binary} failed: {proc.stderr.strip()[:400]}")
    with open(os.path.join(run_dir, "routes.json"), "w") as fh:
        fh.write(proc.stdout)
    return json.loads(proc.stdout)


def route_uri(route_key: str) -> str:
    """'GET|HEAD api/cities' -> 'api/cities'."""
    return route_key.split(" ", 1)[1]


def select_routes(requests, public_get, globs):
    """--only: keep the corpus requests whose route URI matches one of the globs.

    Returns (requests, selected public GET route keys). Every glob must select at
    least one corpus request: a typo must not pass by comparing nothing."""
    unmatched = [g for g in globs if not any(fnmatch.fnmatchcase(route_uri(r["route"]), g) for r in requests)]
    if unmatched:
        raise HarnessError(f"--only: no corpus request for {','.join(unmatched)} (globs match the route URI, e.g. api/meetups)")
    keep = lambda key: any(fnmatch.fnmatchcase(route_uri(key), g) for g in globs)
    return [r for r in requests if keep(r["route"])], [k for k in public_get if keep(k)]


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
            resp = send(side["port"], "GET", "/api/cities?search=parity-sentinel-", {"Accept": "application/json"}, PREFLIGHT_IP)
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
            db.execute(side["db"], "DELETE FROM cities WHERE slug LIKE 'parity-sentinel-%'")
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
        accepted.note_request(req["route"], req["headers"])
        diffs, infos = diff_mod.compare(left, right, "read")
        for d in diffs:
            entry = {"request": rid, "route": req["route"], "target": target, **d}
            idx = accepted.match(req["route"], d, req["headers"])
            if idx is None:
                report["differences"].append(entry)
            else:
                report["accepted"].append({**entry, "accepted_entry": idx})
            if d.get("flag"):
                report["flagged"] += 1
        for i in infos:
            report["info"].append({"request": rid, **i})
    report["stale_accepted"] = accepted.stale()
    report["unexercised_accepted"] = accepted.unexercised()
    return report
