"""`tools/upstream/scheduled`: run `check` weekly on this machine and say so once per new release.

Replaces the former GitHub Actions schedule (the project runs no CI). A systemd user timer starts
`scheduled run` every Monday; `Persistent=true` catches up on a Monday the machine was off.

`run` starts `check`, keeps its output in `<work-dir>/last-run.log`, and raises a desktop
notification:
- new version (exit 10): once per finding; the same "new version" lines next week stay quiet,
- error (exit 1): every time, so a broken check never looks like "up to date",
- up to date (exit 0): no notification; the remembered finding is cleared.
`run` exits 0 for "up to date" and "new version" and 1 for an error, so only a broken check marks
the unit as failed (`systemctl --user --failed`).
"""

from __future__ import annotations

import argparse
import datetime as dt
import glob
import hashlib
import json
import os
import shutil
import subprocess
import sys

from .check import EXIT_ERROR, EXIT_NEW_VERSION, EXIT_UP_TO_DATE, REPO_ROOT, TOOL_DIR

UNIT = "einundzwanzig-portal-upstream-check"
CALENDAR = "Mon *-*-* 06:00:00"
STATE_FILE = "notified.json"
LOG_FILE = "last-run.log"


def unit_dir() -> str:
    base = os.environ.get("XDG_CONFIG_HOME") or os.path.join(os.path.expanduser("~"), ".config")
    return os.path.join(base, "systemd", "user")


def render_units(repo_root: str, python: str) -> dict[str, str]:
    script = os.path.join(repo_root, "tools", "upstream", "scheduled")
    service = f"""[Unit]
Description=Check for a newer laravel-rust or @fluxui-dev/react ({repo_root})
After=network-online.target
Wants=network-online.target

[Service]
Type=oneshot
WorkingDirectory={repo_root}
ExecStart={python} {script} run
Nice=19
IOSchedulingClass=idle
TimeoutStartSec=10min
"""
    timer = f"""[Unit]
Description=Weekly upstream check for einundzwanzig-portal-rust

[Timer]
OnCalendar={CALENDAR}
Persistent=true
RandomizedDelaySec=15min

[Install]
WantedBy=timers.target
"""
    return {f"{UNIT}.service": service, f"{UNIT}.timer": timer}


def finding_key(output: str) -> str:
    """The "new version" lines identify a finding; the rest of the output may vary run to run."""
    lines = sorted(line.strip() for line in output.splitlines() if line.startswith("new version:"))
    return hashlib.sha256("\n".join(lines).encode()).hexdigest()


def load_state(path: str) -> dict:
    try:
        with open(path, encoding="utf-8") as fh:
            return json.load(fh)
    except FileNotFoundError:
        return {}
    except (OSError, ValueError):
        # A corrupt state file only costs one repeated notification.
        return {}


def save_state(path: str, state: dict) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8") as fh:
        json.dump(state, fh, indent=2)
    os.replace(tmp, path)


def decide(code: int, output: str, state: dict) -> tuple[str | None, dict]:
    """Return (notification kind or None, new state)."""
    if code == EXIT_UP_TO_DATE:
        return None, {}
    if code == EXIT_NEW_VERSION:
        key = finding_key(output)
        if state.get("finding") == key:
            return None, state
        return "new", {"finding": key, "notified_at": dt.datetime.now(dt.timezone.utc).isoformat()}
    return "error", state


def summary(kind: str, code: int, output: str, report: str | None) -> tuple[str, str]:
    if kind == "new":
        found = [l.removeprefix("new version: ") for l in output.splitlines() if l.startswith("new version:")]
        title = "Upstream: " + "; ".join(found)
        body = [l for l in output.splitlines() if l.startswith(("bridges:", "release notes:"))]
        if report:
            body.append(f"Report: {report}")
        body.append("Next: /upstream-harvest in Claude Code writes the upgrade plan")
        return title, "\n".join(body)
    tail = [l for l in output.splitlines() if l.strip()][-3:]
    return f"Upstream check failed (exit {code})", "\n".join(tail)


def notify(title: str, body: str, urgency: str) -> None:
    exe = shutil.which("notify-send")
    if exe:
        result = subprocess.run([exe, "--app-name=upstream-check", f"--urgency={urgency}", title, body],
                                check=False, capture_output=True, text=True)
        if result.returncode == 0:
            return
    # No desktop session: the journal still has it (`journalctl --user -u <unit>`).
    print(f"{title}\n{body}", file=sys.stderr)


def newest_report(work_dir: str) -> str | None:
    reports = glob.glob(os.path.join(work_dir, "report-*.md"))
    return max(reports, key=os.path.getmtime) if reports else None


def cmd_run(args: argparse.Namespace) -> int:
    work = os.path.abspath(args.work_dir)
    os.makedirs(work, exist_ok=True)
    cmd = [sys.executable, os.path.join(TOOL_DIR, "check"), "--work-dir", work, *args.check_args]
    result = subprocess.run(cmd, check=False, capture_output=True, text=True, cwd=REPO_ROOT)
    output = result.stdout + result.stderr
    print(output, end="")
    stamp = dt.datetime.now().astimezone().isoformat(timespec="seconds")
    with open(os.path.join(work, LOG_FILE), "w", encoding="utf-8") as fh:
        fh.write(f"# {stamp} exit {result.returncode}\n{output}")

    state_path = os.path.join(work, STATE_FILE)
    kind, state = decide(result.returncode, output, load_state(state_path))
    save_state(state_path, state)
    if kind:
        title, body = summary(kind, result.returncode, output, newest_report(work))
        notify(title, body, "normal" if kind == "new" else "critical")
    return EXIT_UP_TO_DATE if result.returncode in (EXIT_UP_TO_DATE, EXIT_NEW_VERSION) else EXIT_ERROR


def systemctl(*argv: str) -> None:
    subprocess.run(["systemctl", "--user", *argv], check=True)


def cmd_install(args: argparse.Namespace) -> int:
    target = unit_dir()
    os.makedirs(target, exist_ok=True)
    for name, text in render_units(REPO_ROOT, sys.executable).items():
        with open(os.path.join(target, name), "w", encoding="utf-8") as fh:
            fh.write(text)
    systemctl("daemon-reload")
    systemctl("enable", "--now", f"{UNIT}.timer")
    print(f"installed {UNIT}.timer ({CALENDAR}, catches up after downtime) in {target}")
    systemctl("list-timers", f"{UNIT}.timer", "--no-pager")
    return 0


def cmd_remove(args: argparse.Namespace) -> int:
    subprocess.run(["systemctl", "--user", "disable", "--now", f"{UNIT}.timer"], check=False)
    for name in render_units(REPO_ROOT, sys.executable):
        path = os.path.join(unit_dir(), name)
        if os.path.exists(path):
            os.remove(path)
    systemctl("daemon-reload")
    print(f"removed {UNIT}.timer and .service")
    return 0


def cmd_status(args: argparse.Namespace) -> int:
    subprocess.run(["systemctl", "--user", "list-timers", f"{UNIT}.timer", "--no-pager"], check=False)
    log = os.path.join(os.path.abspath(args.work_dir), LOG_FILE)
    if os.path.exists(log):
        with open(log, encoding="utf-8") as fh:
            print(fh.read(), end="")
    else:
        print("no run yet")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="tools/upstream/scheduled", description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--work-dir", default=os.path.join(TOOL_DIR, ".work"), metavar="DIR")
    sub = parser.add_subparsers(dest="command", required=True)
    run = sub.add_parser("run", help="run check once and notify (what the timer calls)")
    run.add_argument("check_args", nargs=argparse.REMAINDER, help="passed on to check (after --)")
    sub.add_parser("install", help="write and enable the systemd user timer")
    sub.add_parser("remove", help="disable and delete the systemd user timer")
    sub.add_parser("status", help="next run and the last run's output")
    args = parser.parse_args(argv)
    if args.command == "run" and args.check_args[:1] == ["--"]:
        args.check_args = args.check_args[1:]
    return {"run": cmd_run, "install": cmd_install, "remove": cmd_remove, "status": cmd_status}[args.command](args)
