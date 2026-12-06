"""Bridges against a docs diff: which ones a newer laravel-rust may let us replace.

  candidate  a bridge keyword appears in text the new release adds (docs or release notes)
  review     no keyword hit, but a page or section in the bridge's `docs_checked` changed
  unchanged  neither

Only added text counts: a keyword the old docs already contained says nothing new.
"""

from __future__ import annotations

from dataclasses import dataclass, field

from . import docs, registry


@dataclass
class Evidence:
    where: str  # docs/x.md#anchor or CHANGELOG.md / UPGRADE.md
    title: str
    keyword: str
    line: str
    in_docs_checked: bool


@dataclass
class BridgeResult:
    bridge: registry.Bridge
    status: str  # candidate | review | unchanged
    evidence: list[Evidence] = field(default_factory=list)
    checked_changes: list[str] = field(default_factory=list)  # docs_checked targets that changed
    keywords: list[str] = field(default_factory=list)


def _split_target(target: str) -> tuple[str, str | None]:
    page, _, anchor = target.partition("#")
    return page, anchor or None


def checked_changes(bridge: registry.Bridge, changes: dict[str, docs.PageChange]) -> list[str]:
    hits = []
    for target in bridge.docs_checked:
        page, anchor = _split_target(target)
        change = changes.get(page)
        if change is None:
            continue
        if anchor is None or change.status != "changed":
            hits.append(f"{target} ({change.status})")
            continue
        subtree = docs.subtree_keys(change.new_sections, anchor) | docs.subtree_keys(change.old_sections, anchor)
        touched = sorted(subtree & change.changed_keys())
        if touched:
            hits.append(f"{target} (sections changed: {', '.join(touched)})")
    return hits


def _clip(line: str, width: int = 160) -> str:
    line = line.strip()
    return line if len(line) <= width else line[: width - 1] + "…"


def match(bridges: list[registry.Bridge], page_changes: list[docs.PageChange],
          notes: dict[str, list[str]]) -> list[BridgeResult]:
    """`notes` maps a release-notes file name to the lines the new release adds to it."""
    by_page = {c.page: c for c in page_changes}
    results = []
    for bridge in bridges:
        terms = registry.keywords(bridge)
        patterns = [(term, registry.keyword_pattern(term)) for term in terms]
        checked_pages = {_split_target(t)[0] for t in bridge.docs_checked}
        texts = [(f"{c.page}#{s.key}" if s.key else c.page, s.title or c.page, s.added_lines, c.page in checked_pages)
                 for c in page_changes for s in c.sections]
        texts += [(name, name, lines, False) for name, lines in notes.items()]
        evidence: list[Evidence] = []
        seen: set[tuple[str, str]] = set()
        for where, title, lines, in_checked in texts:
            for line in lines:
                for term, pattern in patterns:
                    if (where, term) in seen or not pattern.search(line):
                        continue
                    seen.add((where, term))
                    evidence.append(Evidence(where, title, term, _clip(line), in_checked))
        evidence.sort(key=lambda e: (not e.in_docs_checked, e.where, e.keyword))
        checked = checked_changes(bridge, by_page)
        status = "candidate" if evidence else "review" if checked else "unchanged"
        results.append(BridgeResult(bridge, status, evidence, checked, terms))
    return results
