---
name: upstream-harvest
description: Plans the adoption of a new laravel-rust (or @fluxui-dev/react) release and changes no code - runs tools/upstream/check, inventories the release notes against our call sites, trial-compiles the new pin in a throwaway worktree, decides every flagged bridge from the new docs with quoted evidence, and writes a phased plan under docs/plans/ with a command-backed Definition of Done per phase, ready to run phase by phase later. Use when the weekly upstream timer (tools/upstream/scheduled) reports a new version, a new laravel-rust version is announced, or the owner asks to plan an upstream upgrade.
---

# Upstream Harvest — plan only

The app pins `laravel-rust` exactly (`Cargo.toml`: `version = "=X"`) and records every piece of custom code that stands in for a missing framework feature in `docs/bridges.toml`. A new release is adopted to gain its fixes and to delete the bridges it makes obsolete, **without changing behaviour**. Tool details: `tools/upstream/README.md`.

**This skill writes a plan and nothing else.** It creates no branch, edits no tracked file, commits nothing, pushes nothing. The owner starts the plan later, phase by phase (`/phase P1` in Claude Code, or by hand). A push to `master` is the production deploy; no phase of the plan pushes or merges either.

The plan is only as good as its evidence. Every claim in it is one of: **measured** (a command you ran in this session, with its output line), **quoted** (text from the new docs or release notes, with page and anchor), or labelled **unverified** with the phase that settles it. A keyword hit in the report is a lead, never a verdict.

## 0. Preconditions

- Working tree clean, on `master`, up to date with `origin/master` (`git status --short` empty, `git fetch && git status -sb` not behind). Otherwise stop and say so.
- No plan for the same version open in `docs/plans/` (`ls docs/plans/*laravel-rust-<new>*`). If one exists, report it and stop; do not write a second.

## 1. Check

```sh
tools/upstream/check
```

- Exit `0`: up to date. Report that and stop; no plan.
- Exit `1`: the check failed (network, registry answer, checksum). Report the error line and stop; never guess a version.
- Exit `10`: a newer version exists. The last output line names the report (`tools/upstream/.work/report-<new>.md`); the new docs are unpacked under `tools/upstream/.work/crates/laravel-rust-<new>/`.

Create the plan's artifact folder now (step 6 names it) and copy the report and the check output into it: `.work/` is a cache and is overwritten by the next run.

## 2. Baseline on master

Measure what is red **before** the upgrade, so no phase later blames the new pin for an old failure or hides one behind it:

```sh
tools/upstream/registry-check
python3 -m unittest discover -s tools/upstream/tests
```

For every failure: the failing line, and the commit that introduced it (`git log -1 --format='%h %s' -- <path>`). Each becomes either a P0 item of the plan (fix first, in its own commit) or a line under "Not to object to" with that commit as proof. The cargo baseline is the first step of P1, not part of planning: planning never builds on `master`.

## 3. Release-notes inventory

Read the report's release-note section and the new `CHANGELOG.md` / `UPGRADE.md` / `docs/upgrade.md` for **every version between the pin and the new one**, not only the newest entry. One row per item:

| # | Version | Item (quoted, shortened) | Kind | Our call sites | Phase |

- **Kind**: breaking, deprecation, new feature, fix, internal.
- **Our call sites**: for breaking items and deprecations, search `src/` and `tests/` for the API named (`rg -n '<symbol>' src tests`) and list `path:line`. "None found" is a result; write the search you ran.
- A new feature that matches a bridge goes to step 5, not here.

## 4. Compile spike (throwaway worktree)

The release notes say what *should* break; the compiler says what *does*. Trial-compile the new pin outside the working tree and throw it away:

```sh
git worktree add --detach tools/upstream/.work/spike-<new> HEAD
cd tools/upstream/.work/spike-<new>
# Cargo.toml: laravel-rust = { version = "=<new>", ... }  (keep the exact `=` pin and the features)
cargo update -p laravel-rust --precise <new>
cargo check --all-targets --message-format short 2>&1 | tee ../spike-<new>.log
cd - && git worktree remove --force tools/upstream/.work/spike-<new>
```

On a machine with a shared compile slot or a cargo wrapper, use it (one build at a time). Copy the log into the artifact folder. In the plan: error count, errors grouped by cause, each group mapped to a row of step 3 (or a new row: "breaking, not in the release notes"). `cargo check` does not run tests or catch behaviour changes; the plan says so and leaves that to the parity phase.

If the spike cannot run (no toolchain, no network), say so in the plan's "Currently valid" block, mark the compile picture **unverified**, and make the spike the first step of P1.

## 5. Bridge verdicts

For **every** bridge the report flags, "possibly replaceable" and "review" alike, decide from source, not from the keyword:

1. Read its `docs/bridges.toml` entry (`paths`, `replaces`, `gap`, `docs_checked`, `delete_when`).
2. Read the bridge code at `paths`, and what it does that a user or the database can see.
3. Read the changed or added sections of the new docs the report names, in `tools/upstream/.work/crates/laravel-rust-<new>/docs/`.
4. Decide one verdict:
   - **replace** — the native API reproduces the bridge's visible behaviour byte for byte, and `delete_when` holds;
   - **narrow** — part of it is native now; say which part stays and the new `gap` text;
   - **keep** — the release does not cover it; give the new `gap` or `docs_checked` text if wording or anchors moved;
   - **noise** — the keyword hit is unrelated; one sentence why.
5. Evidence: the deciding sentence from the new docs quoted verbatim with `page#anchor`, and for replace/narrow the behaviour difference parity would show (output format, status code, error text, rounding) or "none expected, because …".

With 6 or more flagged bridges, split them into groups of about 6 by area and hand each group to a fresh subagent if your harness has them, with steps 1–5 as its brief and this return shape per bridge: `id | verdict | quoted evidence (page#anchor) | visible difference | new gap/docs_checked text | effort S/M/L`. Spot-check two returned quotes per group yourself with `rg -F` in the new docs; a quote that is not there sends the group back.

## 6. Write the plan

Path: `docs/plans/<YYYY-MM-DDTHHMM>-laravel-rust-<new>-upgrade.md`, local time of the request, no colon; artifacts in the folder of the same name without `.md` (report, check output, spike log, verdict table). `docs/plans/` is gitignored and stays local.

Exact structure (the checklist and the `Status` field are parsed by the owner's `/phase` tooling: keep each phase line short, no backticks, and keep the status values `Entwurf` / `In Arbeit` / `Abgeschlossen` verbatim):

```markdown
# Upgrade laravel-rust <pin> to <new>

- [ ] P1: Bump the pin and compile on a branch
- [ ] P2: Pass the cargo gates on the new pin
- [ ] P3: Pass the parity gates on the new pin
- [ ] P4: Replace bridges, group A
- [ ] P5: Narrow and recheck bridges, update the registry
- [ ] P6: Hand back the branch

- **Date:** <YYYY-MM-DD>
- **Status:** Entwurf
- **Slug:** laravel-rust-<new>-upgrade
- **Source:** tools/upstream/check, report-<new>.md (copied to the artifact folder)

## Goal
## Scope            (In / Out: Out names at least "no push, no merge, no behaviour change, no unrelated refactor")
## Baseline         (step 2: what is red on master today, with the introducing commit)
## Release notes    (step 3 table)
## Compile spike    (step 4: error count, groups, mapping to release-note rows; or "unverified")
## Bridge verdicts  (step 5 table; replace/narrow first, then keep, then noise)
## Approach         (chosen order and why; rejected alternatives in one line each)
## Steps            (numbered, each producing something testable, tagged with its phase)
## Risks & edge cases
## Test strategy
## Definition of Done (per phase)
## Open questions   (only decisions that need the owner: a behaviour change, an accepted.json entry, a bridge whose delete_when is unclear)
## Currently valid  (empty; one line per later correction)
## Leftovers        (empty; at close every open item gets an owner)
```

Phase content, 3 to 7 phases, adapted to what steps 2–5 found (drop P4/P5 when no bridge changes; split P4 when replace work exceeds about 6 bridges; add P0 when the baseline is red; add a @fluxui-dev/react phase when that package is newer):

- **P1** — `git switch -c upstream/laravel-rust-<new>`, bump `Cargo.toml` (exact `=` pin, features kept), `cargo update -p laravel-rust --precise <new>`, work through every breaking row of the release-notes table at its listed call sites. One commit.
- **P2** — `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test`. A failure that the release explains is fixed in code; a test is never adapted to make a behaviour change pass. An unexplained failure stops the phase and goes to Open questions.
- **P3** — on `cargo build --release`, from `tools/parity/README.md`: `tools/parity/run.sh --read`, `--schema`, `--write`, `--scenario compat-sanctum`; each `differences=0`, no new `accepted.json` entry. A new difference is a behaviour change the framework brought in: report it, never accept it inside the phase.
- **P4** — the replace verdicts in report order, one commit per bridge, P2 and P3 gates after each.
- **P5** — narrow verdicts and every `gap`/`docs_checked` update; `docs/bridges.toml`: `framework = "laravel-rust <new>"`, `checked_on = "<date>"`; `tools/upstream/registry-check` → `result=PASS`; `python3 -m unittest discover -s tools/upstream/tests` → `OK`.
- **@fluxui-dev/react** (when newer) — bump `package.json`, `npm install`, `npm run types:check`, `npm run check`, `npm run build`, and the pages checked in a browser with an empty console.
- **Last phase** — hand back: branch and commits, versions old → new, every breaking row and how it was handled, gate outputs, bridges removed/narrowed/kept with reasons, decisions left for the owner. No push, no merge.

**Definition of Done**: one entry per phase, each criterion as `<criterion> — <command> → <expected result>` (exit code, an output line, a count). Close with "Not to object to (all phases)": the pre-existing failures from the baseline with their commits, and the `.work/` cache.

## 7. Check the plan before handing it over

Read it once more as the person who will run P1 with nothing but this file. If a subagent with a fresh context is available, give it the plan and this list instead of doing it yourself:

- every quoted docs sentence is found verbatim (`rg -F '<quote>' tools/upstream/.work/crates/laravel-rust-<new>/docs`);
- every `path:line` exists at `HEAD`;
- every breaking release-note row and every spike error group is owned by a phase;
- every flagged bridge has a verdict; every replace/narrow has a visible-difference line;
- every DoD criterion names a command and a pass result;
- no step edits code during planning, pushes, or merges; the checklist has 3–7 lines in the exact `- [ ] P<n>: <title>` form and nothing else in the file starts with `- [ `.

Fix what it finds, then check again until it is clean.

## 8. Hand back

To the console, short: the plan's path, versions old → new, the counts (breaking items, spike errors, bridges replace/narrow/keep/noise), the open owner decisions, and how to start: `/phase P1` in Claude Code, or P1's steps by hand. Confirm `git status --short` is empty and no worktree is left (`git worktree list`).
