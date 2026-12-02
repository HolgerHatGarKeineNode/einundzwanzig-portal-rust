"""Verdict and the one summary line of a corpus run (selftest, mutation-probe, read)."""

from __future__ import annotations

from .mutation_proxy import KINDS


def status_histogram(pairs):
    statuses = {}
    for _, _, _, left, _ in pairs:
        statuses[left["status"]] = statuses.get(left["status"], 0) + 1
    return statuses


def verdict(mode, report, pairs, summary, elapsed, ledger=None, only=None, required_routes=None):
    """Return (ok, summary line). Fills throttled_responses, unsent_routes and planted into the report.

    Floor: at least one request per required route (the covered public GET routes, or the
    --only selection of them) was actually exchanged, and requests >= the number of those
    routes. A 429 on either side counts as throttled and fails every mode."""
    throttled = sum(1 for _, _, _, l, r in pairs for c in (l, r) if c["status"] == 429)
    report["throttled_responses"] = throttled
    report["throttled_by_side"] = {"left": sum(1 for p in pairs if p[3]["status"] == 429),
                                   "right": sum(1 for p in pairs if p[4]["status"] == 429)}
    n_diff, n_req = len(report["differences"]), len(pairs)
    selection = ""
    required = sorted(set(required_routes or []))
    sent = {p[0].get("route") for p in pairs}
    unsent = [k for k in required if k not in sent]
    report["unsent_routes"] = unsent
    if required_routes is not None:
        required_requests = max(1, len(required))
    elif only:
        required_requests = max(1, only["public_get_routes"])
    else:
        required_requests = summary["public_get_routes"]
    if only:
        selection = (f" only={','.join(only['globs'])} selected_routes={only['routes']} "
                     f"selected_public_get_routes={only['public_get_routes']}")
    common = (f"requests={n_req} floor={required_requests} unsent_routes={len(unsent)} "
              f"public_get_routes={summary['public_get_routes']} differences={n_diff} "
              f"accepted={len(report['accepted'])} stale_accepted={len(report['stale_accepted'])} "
              f"unexercised_accepted={len(report['unexercised_accepted'])} "
              f"flagged={report['flagged']} info={len(report['info'])} throttled={throttled} "
              f"egress_log_lines={report['egress_attempts_in_app_logs']} elapsed_s={elapsed:.0f}{selection}")
    if mode == "mutation-probe":
        planted = {(e["request"], e["where"], e["path"]) for e in ledger}
        reported = {(d["request"], d["where"], d["path"]) for d in report["differences"]}
        report["planted"] = ledger
        ok = len(ledger) == len(KINDS) and planted == reported and n_diff == len(KINDS) and throttled == 0
        kinds = ",".join(e["kind"] for e in ledger)
        return ok, (f"parity: mode=mutation-probe result={'PASS' if ok else 'FAIL'} planted={len(planted)} "
                    f"reported={len(reported)} matched={len(planted & reported)} missed={len(planted - reported)} "
                    f"unexpected={len(reported - planted)} kinds={kinds} {common}")
    # A 429 outside a throttle scenario means the harness itself tripped the
    # limiter; even a symmetric 429 pair compares "equal" and tests nothing.
    ok = (n_diff == 0 and n_req >= required_requests and not unsent and not report["stale_accepted"]
          and throttled == 0)
    return ok, f"parity: mode={mode} result={'PASS' if ok else 'FAIL'} {common}"
