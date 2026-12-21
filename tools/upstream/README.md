# Upstream harvest helper

Finds new `laravel-rust` and `@fluxui-dev/react` releases and maps what changed in the framework
docs onto the bridge registry `docs/bridges.toml`, so that custom code can be replaced by native
features as they ship. The loop an agent follows is the `upstream-harvest` skill
(`.agents/skills/upstream-harvest/SKILL.md`).

Python 3.11 or newer (`tomllib`), standard library only.

## `check`

```sh
tools/upstream/check [--registry-fixture DIR] [--work-dir DIR] [--report PATH] [--root DIR]
```

| Exit | Meaning |
|---|---|
| 0 | up to date; prints `up to date (laravel-rust X, @fluxui-dev/react Y)` |
| 10 | a newer version exists; the report is written, its path is the last line |
| 1 | error (pin unreadable, registry unreachable or answer malformed, checksum mismatch); never "up to date" |

What it does:

1. Reads the pins: `laravel-rust` from `Cargo.toml` (requirement) and `Cargo.lock` (built version, plus
   every `laravel-rust-*` sub-crate), `@fluxui-dev/react` from `package.json` and `package-lock.json`.
   The lock files win; a disagreement is printed as a note.
2. Asks `https://crates.io/api/v1/crates/laravel-rust` for the newest stable, non-yanked version and
   `https://registry.npmjs.org/@fluxui-dev/react` for `dist-tags.latest`. User-Agent
   `einundzwanzig-portal-upstream-check`, nothing else is sent.
3. If laravel-rust is newer: downloads `https://static.crates.io/crates/laravel-rust/laravel-rust-<new>.crate`
   into `.work/cache/`, refuses it unless its SHA-256 matches the checksum crates.io lists, and unpacks
   only `docs/**/*.md`, `CHANGELOG.md` and `UPGRADE.md` into `.work/crates/laravel-rust-<new>/` (no
   links, nothing outside the crate's prefix). The pinned version's docs come from cargo's registry
   (`$CARGO_HOME/registry/src/*/laravel-rust-<pin>/`), or are downloaded the same way.
4. Diffs the docs page by page and section by section. A section starts at a heading outside a code
   fence; its key is the `<a name>` anchor above the heading, else a slug of the heading.
5. Matches every bridge against the text the new release **adds** (changed or new sections, and the
   added lines of CHANGELOG.md / UPGRADE.md):
   - **possibly replaceable**: one of the bridge's keywords appears in added text;
   - **review**: no keyword hit, but a `docs_checked` page (or the section a `#anchor` names, with its
     subsections) changed;
   - **unchanged**: neither.

   Keywords come from the entry: an optional `keywords = [...]` list, code-like tokens in `gap`,
   `replaces` and `delete_when` (`a::b`, `T<U>`, `f()`, snake_case, camelCase with its snake_case form,
   CamelCase), the package of a `vendor/package` in `replaces` (`spatie/laravel-ciphersweet` →
   `ciphersweet`), and the two words after a negation in `gap` (`offers no blind index` → `blind index`).
   Generic words are dropped (`STOPWORDS` in `lib/registry.py`). A hit is a lead, not a finding.
6. Writes the report (default `.work/report-<new>.md`): versions, release notes (also `docs/upgrade.md`
   when the release keeps its upgrade guide there), changed pages with their sections and a capped
   diff, the bridges by status with the evidence lines, and implementer briefs: one for the pin bump,
   one per candidate bridge (files, docs pages, DoD).

A newer `@fluxui-dev/react` alone also exits 10 (report `report-fluxui-<v>.md`); the npm package has
no docs to diff.

`.work/` is gitignored (`tools/upstream/.gitignore`).

### Offline: `--registry-fixture DIR`

Also `UPSTREAM_REGISTRY_FIXTURE=DIR`. The directory answers instead of crates.io and npm, and cargo's
local registry is not consulted. Fixture runs keep their files under `<work-dir>/fixture/`.

```
crates/laravel-rust.json        crates.io API answer; missing checksums are computed from what is served
crates/laravel-rust-<v>/        unpacked crate, packed into a deterministic .crate on download
crates/laravel-rust-<v>/FIXTURE.toml   base = "<v0>": start from laravel-rust-<v0>/ and overlay these files
crates/laravel-rust-<v>.crate   a ready .crate, served as is
npm/@fluxui-dev/react.json      npm registry answer
```

The shipped fixture `tests/fixtures/registry` holds six real 0.1.3 docs pages plus `UPGRADE.md` and
`LICENSE.md` (MIT), and a fake 0.1.4 that adds an invented "Blind indexes" section to
`docs/encryption.md` and a `CHANGELOG.md`; the `ciphersweet` bridge comes out as possibly replaceable.

```sh
tools/upstream/check --registry-fixture tools/upstream/tests/fixtures/registry
```

## `registry-check`

```sh
tools/upstream/registry-check [--docs DIR] [--root DIR]
```

Exit 0 and `result=PASS`, or exit 1 with one `FAIL` line per problem. The rule:

- every bridge `paths` entry exists (a path ending in `/` covers everything below it);
- every file under a `scope` path of the registry header is covered by a bridge path or by an
  `[[exempt]]` table with a `reason`; an exempt path must exist and must not also be covered by a bridge;
- every `audit` path exists and is covered by a bridge. `audit` lists the modules the P2-R native
  audit found without a native equivalent (plan file `p2r-native-audit.md`, gitignored, not
  machine-readable), under their current paths;
- `framework = "laravel-rust X"` matches the version in `Cargo.lock`;
- every `docs_checked` page and `#anchor` exists in the pinned version's docs. This needs the pinned
  crate unpacked by cargo (or `--docs DIR`); without it the check prints `docs_checked: SKIPPED` and
  the other checks still decide.

`scope` names the places where code is bridge by nature: `src/php/`, `src/ciphersweet.rs`, `src/ics/`,
`src/http/guards/`, `src/oauth/`, `src/mcp/`, `src/nostr/`. A new file there fails the check until it
gets a bridge entry or an exemption.

## Schedule

The project runs no CI, so the schedule is a systemd user timer on the owner's machine:

```sh
tools/upstream/scheduled install   # write and enable the timer (Mondays 06:00 local, catches up after downtime)
tools/upstream/scheduled status    # next run and the last run's output
tools/upstream/scheduled run       # one run now, as the timer does it
tools/upstream/scheduled remove    # disable and delete the timer
```

`install` writes `einundzwanzig-portal-upstream-check.{service,timer}` to `~/.config/systemd/user/`,
pointing at this checkout. Each run keeps its output in `.work/last-run.log` and the report in
`.work/report-<new>.md`, and raises a desktop notification (`notify-send`):

| check exit | notification | unit result |
|---|---|---|
| 0 up to date | none; the remembered finding is cleared | success |
| 10 new version | once per finding: the same "new version" lines stay quiet next week, a newer release notifies again | success |
| 1 error | every run, urgency critical | failed (`systemctl --user --failed`) |

Without a desktop session the message goes to the journal: `journalctl --user -u einundzwanzig-portal-upstream-check`.

## Tests

```sh
python3 -m unittest discover -s tools/upstream/tests
```

No network. They cover SemVer ordering and pin reading, section parsing and the docs diff, keyword
extraction and matching, the coverage rule (also against this repository's registry), the checksum
check and safe extraction, the fixture overlay, and `check` end to end against the fixture: new
version, up to date, newer npm package alone, malformed answers, a tampered crate, the upgrade guide
inside the docs.
