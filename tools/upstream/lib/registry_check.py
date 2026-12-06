"""`tools/upstream/registry-check`: is docs/bridges.toml complete and does every entry point somewhere real?

Fails (exit 1) on: a bridge or exempt path that does not exist, a file under a `scope` path that
no bridge and no [[exempt]] covers, an `audit` module no bridge covers, an exempt entry without a
reason or already covered by a bridge, a `framework` header that is not the Cargo.lock version,
and a `docs_checked` page or anchor missing from the pinned laravel-rust docs. The docs check
needs the pinned crate unpacked by cargo (or `--docs DIR`); without it that one check is skipped
and the output says so.
"""

from __future__ import annotations

import argparse
import os
import sys

from . import docs, registry, sources, versions
from .check import REPO_ROOT


def docs_problems(reg: registry.Registry, docs_root: str) -> tuple[int, list[str]]:
    problems = []
    checked = 0
    cache: dict[str, set[str] | None] = {}
    for bridge in reg.bridges:
        for target in bridge.docs_checked:
            checked += 1
            page, _, anchor = target.partition("#")
            if page not in cache:
                path = os.path.join(docs_root, page)
                cache[page] = None
                if os.path.isfile(path):
                    with open(path, encoding="utf-8") as fh:
                        cache[page] = docs.anchors(fh.read())
            page_anchors = cache[page]
            if page_anchors is None:
                problems.append(f"{bridge.id}: {target}: no such page")
            elif anchor and anchor not in page_anchors:
                problems.append(f"{bridge.id}: {target}: no such section")
    return checked, problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="tools/upstream/registry-check", description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", default=REPO_ROOT)
    parser.add_argument("--docs", metavar="DIR", help="unpacked laravel-rust crate of the pinned version")
    args = parser.parse_args(sys.argv[1:] if argv is None else argv)
    root = os.path.abspath(args.root)
    try:
        reg = registry.load(root)
        pins = versions.read_pins(root)
    except (registry.RegistryError, versions.VersionError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    failed = False
    result = registry.coverage(reg, root)
    print(f"registry: {len(reg.bridges)} bridges, {len(reg.exempt)} exempt, framework = \"{reg.framework}\"")
    if reg.framework_version != pins.crate_version:
        failed = True
        print(f"FAIL framework: header says \"{reg.framework}\", Cargo.lock builds laravel-rust {pins.crate_version}")
    for owner, path in result.missing_paths:
        print(f"FAIL missing path: {path} ({owner})")
    for path in result.uncovered:
        print(f"FAIL uncovered: {path} (in scope, no bridge path and no [[exempt]] covers it)")
    for path in result.audit_uncovered:
        print(f"FAIL audit module not in the registry: {path}")
    for path in result.stale_exempt:
        print(f"FAIL exempt but covered by a bridge: {path}")
    for path in result.exempt_without_reason:
        print(f"FAIL exempt without reason: {path}")
    for scope in result.scope_missing:
        print(f"FAIL scope path missing: {scope}")
    failed = failed or not result.ok
    print(f"scope: {result.scope_files} files under {len(reg.scope)} paths, {result.covered_by_bridge} covered by "
          f"bridges, {result.covered_by_exempt} exempt, {len(result.uncovered)} uncovered")
    print(f"audit: {len(reg.audit)} modules, {len(result.audit_uncovered)} not covered")

    crate_dir = args.docs or sources.local_crate_dir(versions.CRATE, pins.crate_version)
    if crate_dir:
        checked, problems = docs_problems(reg, crate_dir)
        for problem in problems:
            print(f"FAIL docs_checked: {problem}")
        failed = failed or bool(problems)
        print(f"docs_checked: {checked} targets against {crate_dir}, {len(problems)} missing")
    else:
        print(f"docs_checked: SKIPPED, laravel-rust {pins.crate_version} is not unpacked in the cargo registry "
              "(run `cargo fetch` or pass --docs DIR)")
    print(f"result={'FAIL' if failed else 'PASS'}")
    return 1 if failed else 0
