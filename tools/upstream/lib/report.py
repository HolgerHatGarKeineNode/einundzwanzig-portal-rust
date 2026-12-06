"""The harvest report: Markdown for the console and a ready-to-paste implementer brief per bridge."""

from __future__ import annotations

from dataclasses import dataclass, field

from . import docs, harvest, versions

MAX_NOTES_LINES = 120
MAX_DIFF_LINES = 40


@dataclass
class Context:
    generated_on: str
    source: str  # "crates.io / registry.npmjs.org" or "fixture <dir>"
    pins: versions.Pins
    crate_newest: str
    npm_newest: str
    registry_framework: str
    registry_checked_on: str
    old_docs_dir: str = ""
    new_docs_dir: str = ""
    page_changes: list[docs.PageChange] = field(default_factory=list)
    notes: dict[str, list[str]] = field(default_factory=dict)
    results: list[harvest.BridgeResult] = field(default_factory=list)

    @property
    def crate_is_new(self) -> bool:
        return versions.is_newer(self.crate_newest, self.pins.crate_version)

    @property
    def npm_is_new(self) -> bool:
        return versions.is_newer(self.npm_newest, self.pins.npm_version)


def _status(new: bool) -> str:
    return "**newer release**" if new else "up to date"


def render(ctx: Context) -> str:
    out: list[str] = []
    w = out.append
    old, new = ctx.pins.crate_version, ctx.crate_newest
    title = f"laravel-rust {old} → {new}" if ctx.crate_is_new else f"laravel-rust {old} (up to date)"
    w(f"# Upstream harvest: {title}")
    w("")
    w(f"Generated {ctx.generated_on} by `tools/upstream/check` from {ctx.source}. "
      "Advisory: a keyword hit is a lead to read, not a finding; the docs decide.")
    w("")
    w("## Versions")
    w("")
    w("| Package | Pinned | Newest | Status |")
    w("|---|---|---|---|")
    w(f"| laravel-rust (Cargo.toml `{ctx.pins.crate_requirement}`) | {old} | {new} | {_status(ctx.crate_is_new)} |")
    w(f"| @fluxui-dev/react (package.json `{ctx.pins.npm_requirement}`) | {ctx.pins.npm_version} | {ctx.npm_newest} | "
      f"{_status(ctx.npm_is_new)} |")
    w("")
    subs = sorted(n for n in ctx.pins.lock_crates if n != versions.CRATE)
    if subs:
        w(f"Cargo.lock sub-crates: {', '.join(f'{n} {ctx.pins.lock_crates[n]}' for n in subs)}.")
        w("")
    w(f"Bridge registry `docs/bridges.toml`: framework = \"{ctx.registry_framework}\", checked_on = {ctx.registry_checked_on}.")
    for note in ctx.pins.notes:
        w(f"- Note: {note}")
    w("")
    if ctx.npm_is_new:
        w("### @fluxui-dev/react")
        w("")
        w(f"{ctx.pins.npm_version} → {ctx.npm_newest}. The npm package ships no docs this tool can diff and no bridge "
          "names it; read its release notes, bump `package.json` on the same branch, then run "
          "`npm install`, `npm run types:check`, `npm run check` and `npm run build`.")
        w("")
    if not ctx.crate_is_new:
        return "\n".join(out) + "\n"

    w(f"Docs: old `{ctx.old_docs_dir}`, new `{ctx.new_docs_dir}` (read the full new pages there).")
    w("")
    w("## CHANGELOG / UPGRADE")
    w("")
    if not any(ctx.notes.values()):
        w("Neither CHANGELOG.md, UPGRADE.md nor docs/upgrade.md adds text in the new release.")
        w("")
    for name, lines in ctx.notes.items():
        if not lines:
            continue
        w(f"### {name} (added lines)")
        w("")
        w("```markdown")
        out.extend(lines[:MAX_NOTES_LINES])
        if len(lines) > MAX_NOTES_LINES:
            w(f"... {len(lines) - MAX_NOTES_LINES} more lines in {ctx.new_docs_dir}/{name}")
        w("```")
        w("")

    w("## Changed docs pages")
    w("")
    if not ctx.page_changes:
        w("No docs page changed.")
        w("")
    else:
        w("| Page | Status | Sections (added / changed / removed) |")
        w("|---|---|---|")
        for change in ctx.page_changes:
            parts = []
            for kind in ("added", "changed", "removed"):
                keys = [s.key or "(intro)" for s in change.sections if s.status == kind]
                if keys:
                    parts.append(f"{kind}: {', '.join(keys)}")
            w(f"| {change.page} | {change.status} | {'; '.join(parts) or '-'} |")
        w("")
        for change in ctx.page_changes:
            if change.status != "changed":
                continue
            w(f"<details><summary>diff {change.page}</summary>")
            w("")
            w("```diff")
            out.extend(change.unified[:MAX_DIFF_LINES])
            if len(change.unified) > MAX_DIFF_LINES:
                w(f"... {len(change.unified) - MAX_DIFF_LINES} more diff lines")
            w("```")
            w("")
            w("</details>")
            w("")

    candidates = [r for r in ctx.results if r.status == "candidate"]
    review = [r for r in ctx.results if r.status == "review"]
    unchanged = [r for r in ctx.results if r.status == "unchanged"]
    w("## Bridges")
    w("")
    w(f"{len(candidates)} possibly replaceable, {len(review)} to review (docs_checked changed, no keyword hit), "
      f"{len(unchanged)} unchanged, of {len(ctx.results)}.")
    w("")
    w("### Possibly replaceable")
    w("")
    if not candidates:
        w("None.")
        w("")
    for result in candidates:
        b = result.bridge
        w(f"#### `{b.id}`")
        w("")
        w(f"- Paths: {', '.join(f'`{p}`' for p in b.paths)}")
        w(f"- Replaces: {b.replaces}")
        w(f"- Gap (as of {ctx.registry_framework}): {b.gap}")
        w(f"- docs_checked: {', '.join(b.docs_checked)}")
        if result.checked_changes:
            w(f"- docs_checked changed: {'; '.join(result.checked_changes)}")
        w("- Possibly replaceable by native:")
        for e in result.evidence:
            mark = " (a docs_checked page)" if e.in_docs_checked else ""
            w(f"  - `{e.keyword}` in {e.where} \"{e.title}\"{mark}: {e.line}")
        w("")
    w("### Review: docs_checked changed, no keyword hit")
    w("")
    if not review:
        w("None.")
    for result in review:
        w(f"- `{result.bridge.id}`: {'; '.join(result.checked_changes)}")
    w("")
    w("### Unchanged")
    w("")
    w(", ".join(f"`{r.bridge.id}`" for r in unchanged) or "None.")
    w("")

    w("## Implementer briefs")
    w("")
    w("Hand these over one at a time, in this order. The pin bump comes first; each bridge brief assumes it is done.")
    w("")
    w("### 1. Pin bump")
    w("")
    w("```text")
    out.extend(pin_bump_brief(ctx).splitlines())
    w("```")
    w("")
    for index, result in enumerate(candidates, start=2):
        w(f"### {index}. Bridge `{result.bridge.id}`")
        w("")
        w("```text")
        out.extend(bridge_brief(ctx, result).splitlines())
        w("```")
        w("")
    return "\n".join(out) + "\n"


def pin_bump_brief(ctx: Context) -> str:
    old, new = ctx.pins.crate_version, ctx.crate_newest
    return f"""Repo einundzwanzig-portal-rust. Bump laravel-rust {old} -> {new} on a branch (never on master: a push to master is the production deploy).

Context: Cargo.toml pins `laravel-rust = {{ version = "={old}", ... }}`; the new docs are unpacked in {ctx.new_docs_dir}/docs, the harvest report lists the changed pages and the CHANGELOG/UPGRADE lines.
Task: set the pin to "={new}", run `cargo update -p laravel-rust --precise {new}`, work through UPGRADE.md for {new} if it names changes, change no behaviour.
Files: Cargo.toml, Cargo.lock, plus whatever UPGRADE.md requires.
DoD:
- Cargo.toml says "={new}", Cargo.lock has laravel-rust and every laravel-rust-* sub-crate at {new}.
- cargo build, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test` green, with no test file changed (`git diff master -- tests/` empty).
- Parity gate green on the bumped build: `tools/parity/run.sh --read`, `--schema`, `--write`, `--scenario compat-sanctum`, each differences=0, no new accepted.json entry.
- docs/bridges.toml: framework = "laravel-rust {new}", checked_on = today; `tools/upstream/registry-check` passes.
- A failed build or test on the new pin is a breaking change: report it with the failing output, do not work around it and do not merge.
Proof: the commands above and their summary lines."""


def bridge_brief(ctx: Context, result: harvest.BridgeResult) -> str:
    b = result.bridge
    new = ctx.crate_newest
    leads = "\n".join(f"- `{e.keyword}` in {ctx.new_docs_dir}/{e.where} (\"{e.title}\")" for e in result.evidence)
    checked = "\n".join(f"- {ctx.new_docs_dir}/{t}" for t in b.docs_checked)
    files = "\n".join(f"- {p}" for p in b.paths)
    return f"""Repo einundzwanzig-portal-rust, on the branch that already bumped laravel-rust to {new}. Replace the bridge `{b.id}` with the native feature, if the docs show it covers the bridge.

Context: docs/bridges.toml entry `{b.id}`.
  replaces: {b.replaces}
  gap ({ctx.registry_framework}): {b.gap}
  delete_when: {b.delete_when}
Leads from the harvest report (read the sections, a keyword hit is not proof):
{leads}
Docs pages the bridge was checked against (new version):
{checked}
Files of the bridge:
{files}
Task: first check `delete_when`; if its condition does not hold (data or clients still depend on the PHP behaviour), change nothing and report that. Otherwise, if the native API reproduces the bridge's behaviour byte for byte (responses, stored data, PHP parity), switch the call sites to it and delete the bridge code. If it covers only part, narrow the bridge and rewrite its `gap`. If it does not reproduce the behaviour, change nothing and report why, quoting the docs.
DoD:
- `cargo test` green with the existing tests unchanged (`git diff <bump commit> -- tests/` empty, except deleting a test that only tested removed bridge code, named in the hand-back).
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean.
- Parity gate green: `tools/parity/run.sh --read`, plus the write/scenario modes that reach these files, differences=0; no new accepted.json entry.
- docs/bridges.toml: the `{b.id}` entry removed (or narrowed with a rewritten gap and docs_checked); `tools/upstream/registry-check` passes.
- No behaviour change unless the owner approved it in writing (then the accepted.json entry carries the owner and date).
Proof: the commands above with their summary lines, and the docs section that shows the native feature."""
