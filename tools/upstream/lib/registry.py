"""docs/bridges.toml: the bridge entries, the search keywords each one yields, and the coverage rule.

Coverage rule (registry-check): every file under a `scope` path of the registry header is covered
by some bridge's `paths` (the file itself or a directory above it) or listed in an [[exempt]]
table with its reason; every `audit` path (the P2-R native audit's modules under their current
names) is covered by a bridge; every bridge path and exempt path exists.
"""

from __future__ import annotations

import os
import re
import tomllib
from dataclasses import dataclass, field

REGISTRY = os.path.join("docs", "bridges.toml")
REQUIRED = ("id", "paths", "replaces", "gap", "docs_checked", "delete_when")
_FRAMEWORK = re.compile(r"^laravel-rust\s+(\S+)$")


class RegistryError(Exception):
    pass


@dataclass
class Bridge:
    id: str
    paths: list[str]
    replaces: str
    gap: str
    docs_checked: list[str]
    delete_when: str
    keywords: list[str] = field(default_factory=list)
    cutover: str = ""


@dataclass
class Registry:
    path: str
    framework: str
    checked_on: str
    scope: list[str]
    audit: list[str]
    exempt: list[dict]
    bridges: list[Bridge]

    @property
    def framework_version(self) -> str | None:
        match = _FRAMEWORK.match(self.framework.strip())
        return match.group(1) if match else None


def load(root: str) -> Registry:
    path = os.path.join(root, REGISTRY)
    try:
        with open(path, "rb") as fh:
            data = tomllib.load(fh)
    except (OSError, tomllib.TOMLDecodeError) as exc:
        raise RegistryError(f"cannot read {path}: {exc}") from exc
    bridges = []
    for index, entry in enumerate(data.get("bridge", [])):
        missing = [key for key in REQUIRED if not entry.get(key)]
        if missing:
            raise RegistryError(f"{path}: bridge #{index + 1} ({entry.get('id', '?')}) lacks {', '.join(missing)}")
        bridges.append(Bridge(
            id=entry["id"], paths=list(entry["paths"]), replaces=entry["replaces"], gap=entry["gap"],
            docs_checked=list(entry["docs_checked"]), delete_when=entry["delete_when"],
            keywords=list(entry.get("keywords", [])), cutover=entry.get("cutover", ""),
        ))
    ids = [b.id for b in bridges]
    duplicates = sorted({i for i in ids if ids.count(i) > 1})
    if duplicates:
        raise RegistryError(f"{path}: duplicate bridge ids: {', '.join(duplicates)}")
    return Registry(
        path=path, framework=data.get("framework", ""), checked_on=data.get("checked_on", ""),
        scope=list(data.get("scope", [])), audit=list(data.get("audit", [])),
        exempt=list(data.get("exempt", [])), bridges=bridges,
    )


# --- keywords -------------------------------------------------------------------------------

_BACKTICK = re.compile(r"`([^`]+)`")
_CODE_TOKEN = re.compile(r"[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)+(?:<[A-Za-z, ]+>)?(?:\(\))?"
                         r"|[A-Za-z_][A-Za-z0-9_]*<[A-Za-z, ]+>"
                         r"|[A-Za-z_][A-Za-z0-9_]*\(\)"
                         r"|\b[a-z]+(?:_[a-z][a-z0-9]*)+\b"
                         r"|\b[a-z]+[A-Z][A-Za-z0-9]*\b"
                         r"|\b[A-Z][a-z0-9]+(?:[A-Z][a-z0-9]+)+\b")
_PACKAGE = re.compile(r"(?<![\w/\\:])[a-z0-9-]{2,}/([a-z0-9][a-z0-9-]+)(?![\w(/])")
_NEGATION = re.compile(r"\b(?:no|lacks?|without|offers? no|has no|ships no)\s+([A-Za-z][A-Za-z0-9 .\-]*)", re.I)
_PHRASE_STOP = re.compile(r"\b(?:and|but|so|for|in|on|of|to|that|which|the|a|an|than|as|by|with|is|are|it|its|or)\b", re.I)
# Generic words that would flag every bridge.
STOPWORDS = {
    "laravel", "rust", "php", "request", "response", "string", "option", "result", "the", "app",
    "framework", "docs", "native", "model", "models", "file", "files", "page", "pages", "value",
    "custom", "only", "other", "same", "such", "more", "each", "every", "first", "longer", "way",
    "else", "one", "own", "need", "needs", "match", "test", "tests", "json", "html", "data", "doc",
    "client", "clients", "user", "users", "default", "column", "columns", "table", "tables", "time",
    "change", "changes", "laravel-rust", "image", "images",
    "list", "parameter", "parameters", "format()", "now()", "query()", "url()", "redirect()", "back()", "previous()", "illuminate", "support", "http", "error", "errors",
}


GENERIC_TAILS = {"counterpart", "equivalent", "helper", "helpers", "support", "covers", "defaults",
                 "profile", "way", "longer", "need"}


def _camel_to_snake(name: str) -> str:
    return re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", name).lower()


def _clean(token: str) -> str:
    token = token.strip().strip(".,;:'\"")
    token = re.sub(r"\(.+\)$", "()", token)
    return token.strip()


def keywords(bridge: Bridge) -> list[str]:
    """Terms whose appearance in new docs text may mean the framework now covers the bridge.

    Taken from `keywords` (explicit), backticked spans, code-like tokens (`a::b`, `T<U>`, `f()`,
    snake_case, camelCase, CamelCase, plus the snake_case form of a camelCase PHP name), the
    package name of a `vendor/package` reference, and the 1-2 words after a negation in `gap`
    ("no blind index" -> "blind index").
    """
    found: list[str] = []
    seen: set[str] = set()

    def add(term: str, explicit: bool = False) -> None:
        term = term.strip() if explicit else _clean(term)
        if not explicit:
            short = len(term) < 4 and not re.fullmatch(r"[A-Z0-9]{3}", term)
            if short or term.lower() in STOPWORDS or not re.search(r"[A-Za-z]", term):
                return
        if term and term.lower() not in seen:
            seen.add(term.lower())
            found.append(term)

    for term in bridge.keywords:
        add(term, explicit=True)
    texts = (bridge.gap, bridge.replaces, bridge.delete_when)
    for text in texts:
        for span in _BACKTICK.findall(text):
            if _CODE_TOKEN.fullmatch(span.strip()):
                add(span)
        for token in _CODE_TOKEN.findall(text):
            add(token)
            last = token.split("::")[-1]
            if re.fullmatch(r"[a-z]+[A-Z]\w*", last):
                add(_camel_to_snake(last))
    for package in _PACKAGE.findall(bridge.replaces):
        add(re.sub(r"^laravel-", "", package))
    for match in _NEGATION.finditer(bridge.gap):
        phrase = re.split(r"[.,;:()]", match.group(1))[0]
        phrase = _PHRASE_STOP.split(phrase)[0].strip()
        words = [w for w in phrase.split()[:2] if not w.endswith("-")]
        if not words or words[-1].lower() in GENERIC_TAILS:
            continue
        # A lone lower-case word ("connection") is too common; an acronym ("JWT") is not.
        if len(words) == 1 and not re.fullmatch(r"[A-Z0-9]{2,}", words[0]):
            continue
        add(" ".join(words))
    return found


def keyword_pattern(term: str) -> re.Pattern:
    """Case-insensitive, on word boundaries, a plain word or phrase may take a plural ending."""
    escaped = re.escape(term)
    plural = r"(?:e?s)?" if re.fullmatch(r"[A-Za-z][A-Za-z ]*", term) else ""
    lead = r"(?<![\w:])" if term[0].isalnum() or term[0] == "_" else ""
    tail = r"(?![\w])" if term[-1].isalnum() or term[-1] == "_" else ""
    return re.compile(lead + escaped + plural + tail, re.I)


# --- coverage -------------------------------------------------------------------------------

def _norm(path: str) -> str:
    return path.rstrip("/")


def _covered_by(file_rel: str, paths: list[str]) -> str | None:
    for path in paths:
        p = _norm(path)
        if file_rel == p or file_rel.startswith(p + "/"):
            return path
    return None


def _files_under(root: str, rel: str) -> list[str]:
    full = os.path.join(root, rel)
    if os.path.isfile(full):
        return [_norm(rel)]
    files = []
    for dirpath, _dirs, names in os.walk(full):
        for name in names:
            if name.endswith(".pyc") or name.startswith("."):
                continue
            files.append(os.path.relpath(os.path.join(dirpath, name), root).replace(os.sep, "/"))
    return sorted(files)


@dataclass
class CoverageResult:
    missing_paths: list[tuple[str, str]] = field(default_factory=list)  # (bridge id or "exempt", path)
    uncovered: list[str] = field(default_factory=list)
    audit_uncovered: list[str] = field(default_factory=list)
    stale_exempt: list[str] = field(default_factory=list)
    exempt_without_reason: list[str] = field(default_factory=list)
    scope_missing: list[str] = field(default_factory=list)
    scope_files: int = 0
    covered_by_bridge: int = 0
    covered_by_exempt: int = 0

    @property
    def ok(self) -> bool:
        return not (self.missing_paths or self.uncovered or self.audit_uncovered or self.stale_exempt
                    or self.exempt_without_reason or self.scope_missing)


def coverage(registry: Registry, root: str) -> CoverageResult:
    result = CoverageResult()
    bridge_paths = []
    for bridge in registry.bridges:
        for path in bridge.paths:
            bridge_paths.append(path)
            if not os.path.exists(os.path.join(root, path)):
                result.missing_paths.append((bridge.id, path))
    exempt_paths = []
    for entry in registry.exempt:
        path = entry.get("path", "")
        if not entry.get("reason"):
            result.exempt_without_reason.append(path)
        if not os.path.exists(os.path.join(root, path)):
            result.missing_paths.append(("exempt", path))
            continue
        exempt_paths.append(path)
        if _covered_by(_norm(path), bridge_paths):
            result.stale_exempt.append(path)
    if not registry.scope:
        result.scope_missing.append("(the registry header names no `scope`)")
    for scope in registry.scope:
        if not os.path.exists(os.path.join(root, scope)):
            result.scope_missing.append(scope)
            continue
        for file_rel in _files_under(root, scope):
            result.scope_files += 1
            if _covered_by(file_rel, bridge_paths):
                result.covered_by_bridge += 1
            elif _covered_by(file_rel, exempt_paths):
                result.covered_by_exempt += 1
            else:
                result.uncovered.append(file_rel)
    for path in registry.audit:
        if not os.path.exists(os.path.join(root, path)):
            result.missing_paths.append(("audit", path))
        elif not _covered_by(_norm(path), bridge_paths):
            result.audit_uncovered.append(path)
    return result
