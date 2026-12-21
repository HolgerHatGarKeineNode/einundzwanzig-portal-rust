---
name: upstream-harvest
description: Reacts to a new laravel-rust (or @fluxui-dev/react) release - runs tools/upstream/check, reads the harvest report, bumps the pin on a branch, gates it with cargo and the parity harness, and replaces bridges with new native features one at a time. Use when the weekly upstream timer (tools/upstream/scheduled) reports a new version, a new laravel-rust version is announced, or the owner asks to harvest upstream changes.
---

# Upstream Harvest

The app pins `laravel-rust` exactly (`Cargo.toml`: `version = "=X"`) and records every piece of custom code that stands in for a missing framework feature in `docs/bridges.toml`. When a new release appears, the goal is to adopt it and to delete the bridges it makes obsolete, without changing behaviour. Tool details: `tools/upstream/README.md`.

**A push to `master` is the production deploy.** This loop never pushes and never merges. It ends with a branch and a hand-back to the console.

## 1. Check

```sh
tools/upstream/check
```

- Exit `0`: up to date, stop.
- Exit `1`: the check itself failed (network, registry answer, checksum). Report the error line; do not guess a version.
- Exit `10`: a newer version exists. The report path is the last output line (`tools/upstream/.work/report-<new>.md`, gitignored). The new docs are unpacked next to it under `.work/crates/laravel-rust-<new>/docs/`.

## 2. Read the report

- **Versions**: a minor bump before 1.0 (0.1 → 0.2) may break the public API (UPGRADE.md says so); a patch bump never should.
- **CHANGELOG / UPGRADE**: the release notes, including `docs/upgrade.md` where the release keeps them. Every breaking item there is work for step 3.
- **Changed docs pages**: per page, the sections added, changed and removed.
- **Bridges**: "possibly replaceable" (a bridge keyword appears in added text), "review" (a page or section in the bridge's `docs_checked` changed, no keyword), "unchanged". A keyword hit is a lead to read, not proof.
- **Implementer briefs**: one for the pin bump, one per candidate bridge, ready to hand to the implementer.

## 3. Bump the pin on a branch

```sh
git switch -c upstream/laravel-rust-<new>
# Cargo.toml: laravel-rust = { version = "=<new>", ... }  (keep the exact `=` pin and the features)
cargo update -p laravel-rust --precise <new>
```

Work through the release's upgrade notes. Then run the repo's gates (AGENTS.md; on a machine with a shared compile slot, run cargo through that wrapper, one build at a time):

```sh
cargo build
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo test
```

A build or test failure on the new pin is a **breaking change**: report it with the failing output and stop. Do not adapt tests to make it pass, do not merge.

## 4. Parity gate

On the bumped release build (`cargo build --release`), from `tools/parity/README.md`:

```sh
tools/parity/run.sh --read
tools/parity/run.sh --schema
tools/parity/run.sh --write
tools/parity/run.sh --scenario compat-sanctum
```

Each must pass with `differences=0` and no new `accepted.json` entry. A new difference is a behaviour change the framework brought in; report it, do not accept it yourself.

## 5. Refactor, one bridge at a time

Take the candidates in report order. For each, hand the report's brief to the implementer (or follow it):

1. Check the bridge's `delete_when`. If it does not hold (data or clients still depend on the PHP behaviour), leave the bridge and note why.
2. Read the new docs sections the report names. Replace the bridge only where the native API reproduces its behaviour byte for byte; otherwise narrow the bridge and rewrite its `gap` against the new docs.
3. Run step 3's cargo gates and step 4's parity gate after each bridge, and commit each bridge separately.

"Review" bridges get a read of their changed `docs_checked` sections; update `docs_checked` and `gap` if the wording moved, even when nothing is replaceable.

## 6. Update the registry

In `docs/bridges.toml`:

- `framework = "laravel-rust <new>"`, `checked_on = "<today>"`.
- Removed bridges deleted, narrowed ones rewritten; `docs_checked` anchors that moved in the new docs corrected.

```sh
tools/upstream/registry-check
python3 -m unittest discover -s tools/upstream/tests
```

`registry-check` must print `result=PASS`: every bridge path exists, every file in the registry's `scope` is covered by a bridge or an `[[exempt]]` entry, and every `docs_checked` page and anchor exists in the new docs.

## 7. Hand back

Report to the console, never push:

- the branch and its commits (pin bump, one per bridge, registry update)
- versions old → new, and the breaking items from the upgrade notes with how each was handled
- the gate outputs: `cargo test` summary, clippy/fmt, each parity mode's summary line, `registry-check`
- bridges removed, narrowed, kept (with the reason), and the leads that turned out to be noise
- anything that needs an owner decision (a behaviour change, an accepted.json entry)

## @fluxui-dev/react

The npm package has no docs to diff and no bridges. When the report shows a newer version, bump `package.json` on the same branch, run `npm install`, `npm run types:check`, `npm run check` and `npm run build`, and check the pages in a browser; report it with the rest.
