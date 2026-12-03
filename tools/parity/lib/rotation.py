"""Rotation of .work/runs: keep the newest N runs per mode, gzip the bulky files of the kept ones.

Runs at harness start, before the new run directory exists. A run directory is "<UTC stamp>-<mode>". Never
touched: a directory younger than LIVE_S without report.json (another harness may still be writing it), and
anything whose name does not have that shape. N comes from PARITY_KEEP_RUNS (default 5, minimum 1).
"""

from __future__ import annotations

import gzip
import os
import re
import shutil
import time

RUN_NAME = re.compile(r"^(\d{8}T\d{6}Z)-([a-z][a-z0-9-]*)$")
DEFAULT_KEEP = 5
LIVE_S = 6 * 3600
COMPRESS_SUFFIXES = (".jsonl", ".log", ".json")
COMPRESS_MIN_BYTES = 64 * 1024


def keep_count(value):
    try:
        return max(1, int(value))
    except (TypeError, ValueError):
        return DEFAULT_KEEP


def plan(entries, keep, now):
    """entries: [(name, mtime, finished)] -> (names to delete, names to compress), each sorted.

    Per mode the newest `keep` runs stay; live runs are neither deleted nor counted."""
    by_mode = {}
    for name, mtime, finished in entries:
        m = RUN_NAME.match(name)
        if not m or (not finished and now - mtime < LIVE_S):
            continue
        by_mode.setdefault(m.group(2), []).append(m.group(1) + "-" + m.group(2))
    delete, compress = [], []
    for names in by_mode.values():
        names.sort(reverse=True)
        compress += names[:keep]
        delete += names[keep:]
    return sorted(delete), sorted(compress)


def _gzip_bulky(run_dir):
    saved = 0
    for dirpath, _dirs, files in os.walk(run_dir):
        for f in files:
            path = os.path.join(dirpath, f)
            if not f.endswith(COMPRESS_SUFFIXES) or f == "report.json" or os.path.islink(path):
                continue
            size = os.path.getsize(path)
            if size < COMPRESS_MIN_BYTES:
                continue
            with open(path, "rb") as src, gzip.open(path + ".gz", "wb") as dst:
                shutil.copyfileobj(src, dst)
            saved += size - os.path.getsize(path + ".gz")
            os.unlink(path)
    return saved


def rotate(runs_dir, keep, now=None):
    """Apply the plan. Returns (deleted count, compressed bytes saved)."""
    if not os.path.isdir(runs_dir):
        return 0, 0
    now = time.time() if now is None else now
    entries = []
    for name in os.listdir(runs_dir):
        path = os.path.join(runs_dir, name)
        if os.path.isdir(path) and not os.path.islink(path):
            entries.append((name, os.path.getmtime(path), os.path.exists(os.path.join(path, "report.json"))))
    delete, compress = plan(entries, keep, now)
    for name in delete:
        shutil.rmtree(os.path.join(runs_dir, name))
    saved = sum(_gzip_bulky(os.path.join(runs_dir, name)) for name in compress)
    return len(delete), saved
