"""Approved differences (accepted.json) for the parity harness.

Matched differences are listed in the report, never hidden. The schema lives in
the `_doc` field of accepted.json and in the Accepted docstring below.
"""

from __future__ import annotations

import fnmatch
import json
import re


class Accepted:
    """accepted.json: approved differences (by the owner or the console). Matched diffs are reported, never hidden.

    An entry matches a difference by route (glob over the route-list key, or a list of
    such globs when one decision covers several routes), where,
    path ([*] = any array index or ICS key such as VEVENT[<uid>]), and, when given, two narrowing fields:
      when         {header name: glob | null} over the REQUEST headers the corpus sent;
                   null means the header must be absent (names case-insensitive)
      left, right  the exact left/right value of the difference as reported
    An entry is exercised when the run's corpus holds a request it could apply to
    (route and `when` match). Only an exercised entry without hits is stale. With a
    route list this holds per glob: a glob the corpus exercised without a single hit
    makes the entry stale (listed in `stale_routes`), so one route that stops
    producing the difference cannot hide behind the others."""

    REQUIRED = ("route", "where", "path", "reason", "approved")
    OPTIONAL = ("when", "left", "right")

    def __init__(self, entries):
        for i, entry in enumerate(entries):
            missing = [k for k in self.REQUIRED if not entry.get(k) and k != "path"]
            if missing:
                raise ValueError(f"accepted.json entry {i} lacks {missing}")
            unknown = sorted(set(entry) - set(self.REQUIRED) - set(self.OPTIONAL))
            if unknown:
                raise ValueError(f"accepted.json entry {i} has unknown keys {unknown}")
            if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", entry["approved"]):
                raise ValueError(f"accepted.json entry {i}: approved must be YYYY-MM-DD")
            route = entry["route"]
            if isinstance(route, list) and (not route or not all(isinstance(g, str) and g for g in route)):
                raise ValueError(f"accepted.json entry {i}: route list must hold non-empty globs")
            if isinstance(route, list) and len(set(route)) != len(route):
                raise ValueError(f"accepted.json entry {i}: duplicate route glob")
        self.entries = entries
        self.globs = [r if isinstance(r, list) else [r] for r in (e["route"] for e in entries)]
        self.hits = [0] * len(entries)
        self.glob_hits = [dict.fromkeys(g, 0) for g in self.globs]
        self.glob_exercised = [dict.fromkeys(g, False) for g in self.globs]

    @classmethod
    def load(cls, path):
        with open(path, encoding="utf-8") as fh:
            data = json.load(fh)
        return cls(data.get("entries", []))

    @staticmethod
    def _path_matches(pattern: str, path: str) -> bool:
        # [*] = any array index, or any ICS key (VEVENT[<uid>], VTIMEZONE[<tzid>]); never a quoted JSON key.
        regex = re.escape(pattern).replace(r"\[\*\]", r"\[(?:\d+|[^\]\"]+)\]")
        return re.fullmatch(regex, path) is not None

    @staticmethod
    def _when_matches(when, request_headers) -> bool:
        sent = {k.lower(): v for k, v in (request_headers or {}).items()}
        for name, pattern in (when or {}).items():
            value = sent.get(name.lower())
            if pattern is None:
                if value is not None:
                    return False
            elif value is None or not fnmatch.fnmatchcase(value, pattern):
                return False
        return True

    @property
    def exercised(self):
        return [any(g.values()) for g in self.glob_exercised]

    def _applies(self, i, route, request_headers):
        """The first route glob of entry i that matches and whose `when` holds, else None."""
        if not self._when_matches(self.entries[i].get("when"), request_headers):
            return None
        return next((g for g in self.globs[i] if fnmatch.fnmatchcase(route, g)), None)

    def note_request(self, route, request_headers):
        """Mark every entry (and route glob) the corpus gives a chance to match."""
        for i in range(len(self.entries)):
            glob = self._applies(i, route, request_headers)
            if glob is not None:
                self.glob_exercised[i][glob] = True

    def match(self, route: str, diff, request_headers=None) -> int | None:
        for i, entry in enumerate(self.entries):
            glob = self._applies(i, route, request_headers)
            if glob is None:
                continue
            if entry["where"] != diff["where"]:
                continue
            if any(side in entry and entry[side] != diff.get(side) for side in ("left", "right")):
                continue
            if self._path_matches(entry.get("path", ""), diff["path"]):
                self.hits[i] += 1
                self.glob_hits[i][glob] += 1
                return i
        return None

    def stale(self):
        out = []
        for i, entry in enumerate(self.entries):
            idle = [g for g in self.globs[i] if self.glob_exercised[i][g] and self.glob_hits[i][g] == 0]
            if idle:
                out.append({**entry, "stale_routes": idle} if isinstance(entry["route"], list) else entry)
        return out

    def unexercised(self):
        return [self.entries[i] for i, done in enumerate(self.exercised) if not done]


class WriteAccepted:
    """accepted.json `write_entries`: approved differences of --write, one scenario at a time.

    An entry names `scenario` (exact id) and `where`. With `step` it matches a difference of that
    step's response whose part is `where` (status | header:<name> | body | target); without `step`
    a difference whose `where` is exactly `where` (db:<table>, broadcast, webhook, queue:<part>).
    Optional narrowing: `kind` (e.g. inserted-count), `path` (as in `entries`, matched against the
    difference's path, or its column for a DB row; absent = any), `left`/`right` (exact values).
    A matched difference moves to the scenario's `accepted` list, never out of the report. An entry
    is exercised when its scenario ran (not NOT-IMPLEMENTED); an exercised entry with 0 hits is
    stale and fails the run, one whose scenario did not run is listed as unexercised."""

    REQUIRED = ("scenario", "where", "reason", "approved")
    # approved_by: who decided; "console (proposed by test-engineer, pending)" marks a proposal that applies
    # in the run but still waits for the console's decision (README "Accepted differences").
    OPTIONAL = ("step", "kind", "path", "left", "right", "approved_by")

    def __init__(self, entries):
        for i, entry in enumerate(entries):
            missing = [k for k in self.REQUIRED if not entry.get(k)]
            if missing:
                raise ValueError(f"accepted.json write entry {i} lacks {missing}")
            unknown = sorted(set(entry) - set(self.REQUIRED) - set(self.OPTIONAL))
            if unknown:
                raise ValueError(f"accepted.json write entry {i} has unknown keys {unknown}")
            if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", entry["approved"]):
                raise ValueError(f"accepted.json write entry {i}: approved must be YYYY-MM-DD")
        self.entries = entries
        self.hits = [0] * len(entries)
        self.exercised = [False] * len(entries)

    @classmethod
    def load(cls, path):
        with open(path, encoding="utf-8") as fh:
            data = json.load(fh)
        return cls(data.get("write_entries", []))

    def _matches(self, entry, diff) -> bool:
        if "step" in entry:
            if diff["where"] != f"response:{entry['step']}" or diff.get("part") != entry["where"]:
                return False
        elif diff["where"] != entry["where"]:
            return False
        if "kind" in entry and diff.get("kind") != entry["kind"]:
            return False
        if any(side in entry and entry[side] != diff.get(side) for side in ("left", "right")):
            return False
        path = diff["path"] if "path" in diff else diff.get("column", "")
        return "path" not in entry or Accepted._path_matches(entry["path"], path or "")

    def apply(self, result):
        """Move the accepted differences of one scenario result aside; a FAIL left with nothing passes."""
        if result["status"] == "NOT-IMPLEMENTED":
            return result
        mine = [i for i, e in enumerate(self.entries) if e["scenario"] == result["id"]]
        for i in mine:
            self.exercised[i] = True
        kept, accepted = [], []
        for d in result["differences"]:
            idx = next((i for i in mine if self._matches(self.entries[i], d)), None)
            if idx is None:
                kept.append(d)
            else:
                self.hits[idx] += 1
                accepted.append({**d, "accepted_entry": idx})
        result["differences"], result["accepted"] = kept, accepted
        if result["status"] == "FAIL" and not kept and not result["calibration_failures"]:
            result["status"] = "PASS"
        return result

    def stale(self):
        return [e for i, e in enumerate(self.entries) if self.exercised[i] and self.hits[i] == 0]

    def unexercised(self):
        return [e for i, e in enumerate(self.entries) if not self.exercised[i]]
