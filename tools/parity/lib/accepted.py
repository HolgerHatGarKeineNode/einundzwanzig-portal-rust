"""Owner-approved differences (accepted.json) for the parity harness.

Matched differences are listed in the report, never hidden. The schema lives in
the `_doc` field of accepted.json and in the Accepted docstring below.
"""

from __future__ import annotations

import fnmatch
import json
import re


class Accepted:
    """accepted.json: owner-approved differences. Matched diffs are reported, never hidden.

    An entry matches a difference by route (glob over the route-list key), where,
    path ([*] = any index), and, when given, two narrowing fields:
      when         {header name: glob | null} over the REQUEST headers the corpus sent;
                   null means the header must be absent (names case-insensitive)
      left, right  the exact left/right value of the difference as reported
    An entry is exercised when the run's corpus holds a request it could apply to
    (route and `when` match). Only an exercised entry without hits is stale."""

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
        self.entries = entries
        self.hits = [0] * len(entries)
        self.exercised = [False] * len(entries)

    @classmethod
    def load(cls, path):
        with open(path, encoding="utf-8") as fh:
            data = json.load(fh)
        return cls(data.get("entries", []))

    @staticmethod
    def _path_matches(pattern: str, path: str) -> bool:
        regex = re.escape(pattern).replace(r"\[\*\]", r"\[\d+\]")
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

    def _applies(self, entry, route, request_headers) -> bool:
        return fnmatch.fnmatchcase(route, entry["route"]) and self._when_matches(entry.get("when"), request_headers)

    def note_request(self, route, request_headers):
        """Mark every entry the corpus gives a chance to match."""
        for i, entry in enumerate(self.entries):
            if self._applies(entry, route, request_headers):
                self.exercised[i] = True

    def match(self, route: str, diff, request_headers=None) -> int | None:
        for i, entry in enumerate(self.entries):
            if not self._applies(entry, route, request_headers):
                continue
            if entry["where"] != diff["where"]:
                continue
            if any(side in entry and entry[side] != diff.get(side) for side in ("left", "right")):
                continue
            if self._path_matches(entry.get("path", ""), diff["path"]):
                self.hits[i] += 1
                return i
        return None

    def stale(self):
        return [self.entries[i] for i, hits in enumerate(self.hits) if hits == 0 and self.exercised[i]]

    def unexercised(self):
        return [self.entries[i] for i, done in enumerate(self.exercised) if not done]
