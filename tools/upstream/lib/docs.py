"""The framework docs as pages of sections, and what changed between two versions of them.

A section starts at a Markdown heading outside a fenced code block. Its key is the
`<a name="...">` anchor right above the heading (the docs put one before nearly every heading),
otherwise a slug of the heading text; the text before the first heading has the key "".
"""

from __future__ import annotations

import difflib
import os
import re
from dataclasses import dataclass, field

_HEADING = re.compile(r"^(#{1,6})\s+(.*?)\s*#*\s*$")
_ANCHOR = re.compile(r'^\s*<a\s+name="([^"]+)"\s*>\s*</a>\s*$')
_FENCE = re.compile(r"^\s*(```|~~~)")


@dataclass
class Section:
    key: str
    title: str
    level: int
    lines: list[str] = field(default_factory=list)


def slug(text: str) -> str:
    text = re.sub(r"[`*_\[\]()]", "", text.lower())
    return re.sub(r"[^a-z0-9]+", "-", text).strip("-")


def parse_sections(text: str) -> list[Section]:
    sections = [Section("", "", 0)]
    seen: dict[str, int] = {"": 1}
    pending_anchor = None
    in_fence = False
    for line in text.splitlines():
        if _FENCE.match(line):
            in_fence = not in_fence
        heading = None if in_fence else _HEADING.match(line)
        if heading:
            title = heading.group(2)
            key = pending_anchor or slug(title)
            seen[key] = seen.get(key, 0) + 1
            if seen[key] > 1:
                key = f"{key}~{seen[key]}"
            sections.append(Section(key, title, len(heading.group(1)), [line]))
            pending_anchor = None
            continue
        anchor = None if in_fence else _ANCHOR.match(line)
        if anchor:
            pending_anchor = anchor.group(1)
            continue
        if line.strip():
            pending_anchor = None
        sections[-1].lines.append(line)
    return sections


def subtree_keys(sections: list[Section], key: str) -> set[str]:
    """`key` and every deeper section that follows it until the next heading of its level or higher."""
    keys: set[str] = set()
    for index, section in enumerate(sections):
        if section.key != key:
            continue
        keys.add(key)
        for later in sections[index + 1:]:
            if later.level <= section.level:
                break
            keys.add(later.key)
    return keys


def anchors(text: str) -> set[str]:
    return {s.key for s in parse_sections(text)}


@dataclass
class SectionChange:
    key: str
    title: str
    status: str  # added | removed | changed
    added_lines: list[str]


@dataclass
class PageChange:
    page: str  # docs/<name>.md
    status: str  # added | removed | changed
    sections: list[SectionChange]
    unified: list[str]
    old_sections: list[Section]
    new_sections: list[Section]

    def changed_keys(self) -> set[str]:
        return {s.key for s in self.sections}


def _added_lines(old: list[str], new: list[str]) -> list[str]:
    added = []
    matcher = difflib.SequenceMatcher(a=old, b=new, autojunk=False)
    for tag, _i1, _i2, j1, j2 in matcher.get_opcodes():
        if tag in ("insert", "replace"):
            added.extend(line for line in new[j1:j2] if line.strip())
    return added


def diff_page(page: str, old_text: str | None, new_text: str | None) -> PageChange | None:
    if old_text == new_text:
        return None
    old_sections = parse_sections(old_text) if old_text is not None else []
    new_sections = parse_sections(new_text) if new_text is not None else []
    old_by_key = {s.key: s for s in old_sections}
    new_by_key = {s.key: s for s in new_sections}
    changes = []
    for section in new_sections:
        before = old_by_key.get(section.key)
        if before is None:
            changes.append(SectionChange(section.key, section.title, "added", [l for l in section.lines if l.strip()]))
        elif before.lines != section.lines:
            changes.append(SectionChange(section.key, section.title, "changed", _added_lines(before.lines, section.lines)))
    for section in old_sections:
        if section.key not in new_by_key:
            changes.append(SectionChange(section.key, section.title, "removed", []))
    status = "added" if old_text is None else "removed" if new_text is None else "changed"
    unified = list(difflib.unified_diff(
        (old_text or "").splitlines(), (new_text or "").splitlines(),
        fromfile=f"old/{page}", tofile=f"new/{page}", lineterm="", n=2))
    return PageChange(page, status, changes, unified, old_sections, new_sections)


def read_pages(crate_dir: str) -> dict[str, str]:
    """Every docs/**/*.md of an unpacked crate, keyed `docs/<path>.md`."""
    docs_dir = os.path.join(crate_dir, "docs")
    pages = {}
    for dirpath, _dirs, names in os.walk(docs_dir):
        for name in names:
            if name.endswith(".md"):
                path = os.path.join(dirpath, name)
                rel = "docs/" + os.path.relpath(path, docs_dir).replace(os.sep, "/")
                with open(path, encoding="utf-8", errors="replace") as fh:
                    pages[rel] = fh.read()
    return pages


def read_optional(crate_dir: str, name: str) -> str | None:
    path = os.path.join(crate_dir, name)
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8", errors="replace") as fh:
        return fh.read()


def diff_docs(old_pages: dict[str, str], new_pages: dict[str, str]) -> list[PageChange]:
    changes = []
    for page in sorted(set(old_pages) | set(new_pages)):
        change = diff_page(page, old_pages.get(page), new_pages.get(page))
        if change is not None:
            changes.append(change)
    return changes


def added_text(old: str | None, new: str | None) -> list[str]:
    """The non-blank lines `new` adds to `old` (a release-notes file)."""
    if new is None:
        return []
    return _added_lines((old or "").splitlines(), new.splitlines())
