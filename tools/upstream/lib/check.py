"""`tools/upstream/check`: is there a newer laravel-rust or @fluxui-dev/react, and what may it replace?

Exit codes: 0 up to date, 10 newer version found (report written), 1 error.
"""

from __future__ import annotations

import argparse
import datetime as dt
import os
import sys

from . import docs, harvest, registry, report, sources, versions

EXIT_UP_TO_DATE = 0
EXIT_NEW_VERSION = 10
EXIT_ERROR = 1

TOOL_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO_ROOT = os.path.dirname(os.path.dirname(TOOL_DIR))
FIXTURE_ENV = "UPSTREAM_REGISTRY_FIXTURE"
RELEASE_NOTE_PAGES = ("docs/upgrade.md", "docs/changelog.md")


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="tools/upstream/check", description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", default=REPO_ROOT, help="repository root (default: this checkout)")
    parser.add_argument("--registry-fixture", default=os.environ.get(FIXTURE_ENV) or None, metavar="DIR",
                        help=f"answer from a local fixture instead of crates.io/npm (env {FIXTURE_ENV})")
    parser.add_argument("--work-dir", default=os.path.join(TOOL_DIR, ".work"), metavar="DIR",
                        help="cache and report directory (default: tools/upstream/.work, gitignored)")
    parser.add_argument("--report", metavar="PATH", help="report path (default: <work-dir>/report-<new>.md)")
    return parser.parse_args(argv)


def pinned_docs(registry_source, info: dict, version: str, work: str) -> str:
    local = registry_source.local_crate_dir(versions.CRATE, version)
    if local:
        return local
    entry = sources.version_entry(info, version)
    crate = sources.fetch_crate(registry_source, versions.CRATE, entry, os.path.join(work, "cache"))
    return sources.extract_docs(crate, versions.CRATE, version, os.path.join(work, "crates"))


def run(args: argparse.Namespace) -> int:
    root = os.path.abspath(args.root)
    pins = versions.read_pins(root)
    bridges = registry.load(root)
    if args.registry_fixture:
        source = sources.FixtureRegistry(os.path.abspath(args.registry_fixture))
        source_label = f"the registry fixture {args.registry_fixture}"
        work = os.path.join(os.path.abspath(args.work_dir), "fixture")
    else:
        source = sources.NetworkRegistry()
        source_label = "crates.io and registry.npmjs.org"
        work = os.path.abspath(args.work_dir)

    crate_info = source.crate_info(versions.CRATE)
    newest_entry = sources.newest_stable(crate_info)
    npm_info = source.npm_info(versions.NPM_PACKAGE)
    npm_newest = (npm_info.get("dist-tags") or {}).get("latest")
    if not npm_newest:
        raise sources.SourceError(f"npm answer for {versions.NPM_PACKAGE} has no dist-tags.latest")

    ctx = report.Context(
        generated_on=dt.date.today().isoformat(), source=source_label, pins=pins,
        crate_newest=newest_entry["num"], npm_newest=npm_newest,
        registry_framework=bridges.framework, registry_checked_on=bridges.checked_on,
    )
    if bridges.framework_version != pins.crate_version:
        pins.notes.append(f"docs/bridges.toml says framework = \"{bridges.framework}\", the build uses "
                          f"laravel-rust {pins.crate_version}.")
    if not ctx.crate_is_new and versions.is_newer(pins.crate_version, ctx.crate_newest):
        pins.notes.append(f"The pin {pins.crate_version} is newer than the newest stable release {ctx.crate_newest}.")

    if not ctx.crate_is_new and not ctx.npm_is_new:
        print(f"up to date (laravel-rust {pins.crate_version}, {versions.NPM_PACKAGE} {pins.npm_version})")
        for note in pins.notes:
            print(f"note: {note}")
        return EXIT_UP_TO_DATE

    if ctx.crate_is_new:
        old_dir = pinned_docs(source, crate_info, pins.crate_version, work)
        crate = sources.fetch_crate(source, versions.CRATE, newest_entry, os.path.join(work, "cache"))
        new_dir = sources.extract_docs(crate, versions.CRATE, ctx.crate_newest, os.path.join(work, "crates"))
        ctx.old_docs_dir, ctx.new_docs_dir = old_dir, new_dir
        ctx.page_changes = docs.diff_docs(docs.read_pages(old_dir), docs.read_pages(new_dir))
        ctx.notes = {name: docs.added_text(docs.read_optional(old_dir, name), docs.read_optional(new_dir, name))
                     for name in sources.TOP_LEVEL_FILES}
        ctx.results = harvest.match(bridges.bridges, ctx.page_changes, ctx.notes)
        # 0.2.0 moved its upgrade guide into the docs (docs/upgrade.md); show it with the release notes.
        # harvest already scanned it as a docs page, so it joins `notes` only after matching.
        for change in ctx.page_changes:
            if change.page.lower() in RELEASE_NOTE_PAGES:
                ctx.notes[change.page] = [line for s in change.sections for line in s.added_lines]

    label = ctx.crate_newest if ctx.crate_is_new else f"fluxui-{ctx.npm_newest}"
    path = args.report or os.path.join(os.path.abspath(args.work_dir), f"report-{label}.md")
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(report.render(ctx))

    if ctx.crate_is_new:
        print(f"new version: laravel-rust {pins.crate_version} -> {ctx.crate_newest}")
    else:
        print(f"laravel-rust {pins.crate_version} up to date")
    if ctx.npm_is_new:
        print(f"new version: {versions.NPM_PACKAGE} {pins.npm_version} -> {ctx.npm_newest}")
    else:
        print(f"{versions.NPM_PACKAGE} {pins.npm_version} up to date")
    if ctx.crate_is_new:
        changed = ", ".join(c.page for c in ctx.page_changes) or "none"
        print(f"docs pages changed: {len(ctx.page_changes)} ({changed})")
        added = {name: len(lines) for name, lines in ctx.notes.items() if lines}
        print("release notes: " + (", ".join(f"{n} +{k} lines" for n, k in added.items()) or "no added lines"))
        by_status = {s: [r.bridge.id for r in ctx.results if r.status == s] for s in ("candidate", "review", "unchanged")}
        print(f"bridges: {len(by_status['candidate'])} possibly replaceable ({', '.join(by_status['candidate']) or '-'}), "
              f"{len(by_status['review'])} to review ({', '.join(by_status['review']) or '-'}), "
              f"{len(by_status['unchanged'])} unchanged")
    for note in pins.notes:
        print(f"note: {note}")
    print(f"report: {path}")
    return EXIT_NEW_VERSION


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    try:
        return run(args)
    except (versions.VersionError, registry.RegistryError, sources.SourceError, OSError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return EXIT_ERROR
    except Exception as exc:  # an unexpected answer shape must not pass as "up to date"
        print(f"error: unexpected {type(exc).__name__}: {exc}", file=sys.stderr)
        return EXIT_ERROR
