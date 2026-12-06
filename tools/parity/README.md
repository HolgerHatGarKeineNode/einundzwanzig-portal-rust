# Parity harness

Compares a pinned **reference** (a release bundle of this app the owner approved, left, port 8001)
with the **candidate** (the binary under test plus its tree's assets, right, port 8002) response by
response. Each side runs against its own clone of the sanitized production dump; both share one clock.
Until owner decision B1 (2026-12-06) the left side was the PHP portal; what that comparison accepted,
and what changed when it was retired, is in `docs/deviations.md`. Strategy and diff rules:
`docs/plans/2026-12-01T2239-php-to-rust-migration/test-strategy.md`, section 1 (the plan files are
gitignored, so they exist only on the machine that holds the plan).

The harness sends the same corpus request to the reference and the candidate. It then diffs status,
headers and body. Every difference is reported unless the owner approved it in `accepted.json`, and an
approved one is still listed in the report. `accepted.json` starts empty: the reference is the app
itself, so a difference is a change of the candidate, and a change the owner wants is promoted with a
new reference rather than accepted.

## Prerequisites

- Tools on `PATH`: `psql`, `socat`, `unshare`, `python3` (3.10 or newer), `ip`, `git`, and Pillow
  with WebP support for `python3` (image fixtures and the image diff). `run.sh` checks for them and
  exits 2 if one is missing.
- Unprivileged user namespaces enabled (`unshare --user --map-root-user` must work).
- The parity Postgres (docker container `parity-postgres`, listening on 127.0.0.1:5433)
  holding `parity_base`, the restored and sanitized dump (plan P1, gate G0). Each run
  creates its databases from it with `CREATE DATABASE … TEMPLATE` and drops them at the end.
- A pinned reference (see "The reference"). Without one every mode except `--set-reference` stops
  with exit 2.
- For the candidate modes: a release binary. The default path is
  `<PARITY_NEW_ROOT>/target/release/einundzwanzig-portal-rust` (`cargo build --release`); a binary at
  another path is passed with `--new-binary PATH`. The candidate serves the assets of its tree
  (`PARITY_NEW_ROOT`): `public/build`, `bootstrap/ssr`, `resources/views`, `lang`.
- Configuration: on its first run, `run.sh` copies `parity.env.example` to `.work/parity.env`.
  Edit the copy, not the example. It must hold `APP_KEY` and `CIPHERSWEET_KEY`, the production keys
  the dump's encrypted columns were written with; the harness reads them at run time and never prints
  or writes them, and stops (exit 2, naming the missing key, never a value) without them.

## The reference

The reference store is `.work/reference/` (gitignored with the rest of `.work`; override with
`PARITY_REFERENCE_DIR`, absolute or relative to this repo's root). It holds `bundle/`, a copy of a
release bundle (the binary, `bootstrap/ssr`, `lang`, `resources/views`, `public`, `database`,
`node_modules`), and `manifest.json` with the git sha the bundle was built from and the sha256 of its
binary. Every run hashes the binary again and stops (exit 2) when it no longer matches the manifest,
so a reference cannot drift unnoticed. Every summary line ends with `reference=<short sha>`, and
`report.json` names the reference (sha, binary sha256, tree) and the candidate (binary, tree).

Promoting a reference is one explicit step, after the owner approved the release:

```sh
tools/parity/run.sh --set-reference <bundle dir> --reference-sha <commit>
```

The bundle directory is only read; it is copied into the store and the manifest rewritten. Nothing
else writes there. `--reference-sha` must name a commit of this repository.

After promoting, empty `accepted.json`: the new reference already contains the approved changes, so
their entries turn stale and fail the next run. Their record stays in `docs/deviations.md`. A promotion
can also change what a scenario's calibration expects of the reference (P9 WP3 made a `PUT` on an
unknown web path `404` instead of `405`). So after `--set-reference`, run `--write-selftest` and update
the expectations it flags as calibration failures.

**Bitfest.** A release bundle leaves `public/bitfest` out on purpose (`rsync --exclude bitfest`), and
the deploy links the old site's deck in as `public/bitfest`. The harness mirrors that: every side's
base directory links `public/bitfest` to the deck tracked in this repository (`public/bitfest` of
the tree the harness runs from, `lib/storage_roots.py`, `BITFEST`), whatever the side's own tree holds. Reference and candidate therefore serve the same deck, `/bitfest/*` is compared
like any other file, and it is neither a difference nor an unsent route.

**Golden fixtures.** The harness records nothing for later comparison: there is no `--record` and no
golden fixture, so no gate depends on one. Run data (captures, reports) stays in `.work/` and is never
committed: it is rendered from the production dump and holds real people's data.

## Modes

Start the harness through `run.sh`, never through `harness.py` directly. Pass exactly one mode:

| Command | What it does | Passes when |
|---|---|---|
| `tools/parity/run.sh --set-reference DIR --reference-sha SHA` | pin the bundle in DIR as the reference | `result=PASS reference=<sha>` |
| `tools/parity/run.sh --selftest` | reference against reference, two clones, full corpus | `result=PASS differences=0` |
| `tools/parity/run.sh --mutation-probe` | like `--selftest`, but the right side sits behind a proxy that plants 7 differences (location, decimal, drop, field, ics-dtstart, ics-drop, image-size) | exactly those 7 are reported: `planted=7 … matched=7 missed=0 unexpected=0` |
| `tools/parity/run.sh --inventory` | route-inventory gate only: the candidate's `route:list` against corpus + `exclusions.json` | `result=PASS` |
| `tools/parity/run.sh --read` (default) | reference (port 8001) against candidate (port 8002) | `differences=0`, every covered public GET route actually exchanged (`unsent_routes=0`, `requests >= floor`), no stale accepted entry, no 429 |
| `tools/parity/run.sh --schema` | a base clone the reference migrated against one the candidate migrated (`migrate --force`) | `result=PASS differences=0` (after `schema-exclusions.json`) |
| `tools/parity/run.sh --schema-selftest` | a base clone the reference migrated against a second one | `result=PASS differences=0` |
| `tools/parity/run.sh --schema-mutation-probe` | a reference-migrated clone against one with planted schema mutations (see below) | every planted difference reported and nothing else: `missed=0 unexpected=0` |
| `tools/parity/run.sh --scenario compat-sanctum` | tokens minted the way the PHP portal minted them, sent to reference and candidate (see below) | `differences=0 calibration_failures=0`, no stale accepted entry, no 429 |
| `tools/parity/run.sh --write-inventory` | write-inventory gate only: the candidate's write routes and the frozen Livewire section against `write-inventory.json` | `result=PASS` |
| `tools/parity/run.sh --write [--scope DOMAIN]` | write scenarios, reference against candidate (see Write parity) | every scenario `PASS`: response, DB-state and side-effect differences 0 |
| `tools/parity/run.sh --write-selftest [--scope DOMAIN]` | write scenarios, reference against reference | every scenario `PASS`, `differences=0 calibration_failures=0` |
| `tools/parity/run.sh --write-mutation-probe` | `meetup-events:store` reference against reference, 7 differences planted into the right side's DB, side effects and response, plus a negative control | exactly those 7 reported, the control not: `planted=7 reported=7 missed=0 unexpected=0 control_reported=0` |

The calibration modes (`--selftest`, `--mutation-probe`, `--schema-selftest`,
`--schema-mutation-probe`, `--write-selftest`, `--write-mutation-probe`) run the reference on both
sides (the right one as `reference-b`, port 8011; the mutation proxy listens on 8012) and need no
candidate binary.

Options:

- `--only GLOBS`: comma-separated globs over the route URI, for example
  `--only api/meetups,api/cities` or `--only 'api/meetup*'`. Only the selected corpus requests
  are sent and diffed. The inventory gate still runs on the full corpus and logs its totals,
  and the summary line adds `only=… selected_routes=… selected_public_get_routes=…`.
  A glob that selects no corpus request is an error (exit 2), so a typo cannot pass by
  comparing nothing. With `--mutation-probe` the filter may leave fewer than 7 plantable
  responses, and the probe then fails.
- `--new-binary PATH`: the candidate binary. A relative path is resolved against the directory you
  call `run.sh` from. A missing or non-executable binary ends in `result=NOT-IMPLEMENTED`, exit 3.
- `--keep`: keep the clone databases (`parity_run_<stamp>_a|_b`, `_w<i>r|a|b|s` in the write modes)
  for inspection. Every run starts by dropping clones whose name stamp is more than 24 hours old (left
  behind by a killed run), so a kept clone survives at least that long and a concurrently running
  harness is never touched.
- `--workers N`: parallel exchanges (default 4).
- `--scope DOMAINS` (write modes): comma-separated domains of `write-inventory.json`, e.g.
  `--scope meetups,auth`. An unknown domain, or one without a scenario, is an error (exit 2).
- `--ids IDS` (write modes, with `--scope`): only these scenario ids of the scoped domains,
  comma-separated, for iterating on a few scenarios (`--write --scope auth --ids auth:logout`). An id
  the scope does not contain is an error (exit 2). The gate still checks the whole inventory.
- `PARITY_WRITE_OUTCOMES=1` (environment, write modes): writes `w<n>-outcomes.json` per scenario into the
  run directory with each semantic step's synthetic outcome on both sides (status and the compared body:
  tokens and codes are already masked there). An equal outcome is only worth something when it says
  what the step claims, e.g. a `followed` that is not `null`; this is where to look.

Environment (or the same key in `.work/parity.env`; the environment wins):

- `PARITY_NEW_ROOT`: the candidate's tree, absolute or relative to this repo's root; default this tree.
  The candidate runs from a base directory linking it (see "Per-side base directories"), and
  `--new-binary` defaults to `<PARITY_NEW_ROOT>/target/release/einundzwanzig-portal-rust`. For a build
  in another worktree: `PARITY_NEW_ROOT=<worktree> tools/parity/run.sh --read --new-binary
  <worktree>/target/release/einundzwanzig-portal-rust`. A path that is not a directory is an error (exit 2).
- `PARITY_REFERENCE_DIR`: the reference store (default `tools/parity/.work/reference`).
- `PARITY_KEEP_RUNS` (default 5): finished runs kept per mode in `.work/runs`. At harness start older
  runs are deleted and bulky files (`*.log`, `*.json`, `*.jsonl` over 64 KiB, never `report.json`) of the
  kept ones are gzipped. A run directory without `report.json` that is younger than 6 h is left alone
  (another harness may be writing it).

Exit codes: 0 pass, 1 differences or calibration failed (also: a `migrate` failed in `--schema`),
2 harness error or gate failure (also: `parity_base` busy, no or a changed reference), 3 candidate side
not implemented (no binary, or the clone preflight failed on the candidate).

Run `--write-selftest` and `--write-mutation-probe` after every change to the write mode
(`lib/write*.py`, `lib/dbstate.py`, `lib/sinks.py`).

Run `--selftest` and `--mutation-probe` after every change to the harness, and `--schema-selftest`
and `--schema-mutation-probe` after every change to `lib/schema.py`. A diff engine that has not
shown it can report a planted difference proves nothing with `differences=0`.

### Run-scoped inputs

`harness.py` (`prepare_run_env`) prepares two inputs per run and hands them to both apps:

- `VEREIN_GATE_TOKEN`: a random `parity-gate-<hex>` token, so the corpus can send
  `/api/verein/gated-meetups` with the right, a wrong and no Bearer token. The netns has no egress, so
  the call to the Verein API fails soft and an authorized request answers `[]`.
- Image fixtures: five generated pictures (`lib/images.py`, `write_fixtures`) written to
  `<run>/image-source/parity-fixtures-<stamp>/`. Both apps get `IMAGE_SOURCE_ROOT=<run>/image-source`
  and read `/img` sources relative to it.

### The apps' settings come from `parity.env`, never from a tree's `.env`

Every non-`PARITY_` key of `.work/parity.env` is exported to both apps exactly as written there
(`lib/config.py`, `build_app_env`), the two production keys included, and nothing else is: the apps
start from a base directory without a `.env` (`lib/storage_roots.py`), so an untracked `.env` of
whatever tree a binary comes from cannot decide a result. Both sides get the same settings. On top,
the harness sets the per-clone database (`DATABASE_URL`, `DB_DATABASE`) and `CACHE_STORE=memory`,
`SESSION_DRIVER=memory` (`lib/servers.py`, `new_env`): the database stores expect timestamp columns
the PHP-shaped `cache` and `sessions` tables lack, and production keeps both in Redis, which the
namespace cannot reach. `report.json` lists the names (never values) of the keys the apps received
under `app_settings_from_parity_env`, credentials marked.

`SESSION_LIFETIME` belongs in the copy with production's value (session and XSRF cookie Max-Age; the
framework default is 120 minutes). Reference and candidate get the same value either way, so it does
not decide a difference, but the captures then show what production sends.

### Verdict: floor, unsent routes, throttle

The floor is the set of covered public GET routes (or, with `--only`, the selected ones). A
corpus run passes only if every one of them was actually exchanged (`unsent_routes=0`) and
`requests >= floor`. Every 429 on either side counts in `throttled` (per side in the report as
`throttled_by_side`) and fails the run, because no corpus request is meant to meet a limiter.
The client sends at most 25 requests per source address (`lib/client.py`, `REQUESTS_PER_IP`, spread
over 127.0.0.x). `route:list` names the throttle middleware but not its limit, so the inventory gate
does not check limits; a 429 fails the run instead. `/error/429` is left out of the corpus for the
same reason: its 429 would count as throttled.

### The corpus

`lib/corpus.py` builds the requests from the clone's own data. It follows what production serves:
`/api/meetup-events` and `/api/meetup-events/{date}` (the month path) with `ListMeetupEventsRequest`'s
filters, valid (`meetup_id` as scalar, CSV and array, `country` in either case, `from`/`to`,
`upcoming`, combined, an event with several links) and invalid (422: `limit`, bad ids, a three-letter
country, a malformed date, `to` before `from`, `upcoming` with `from` or as `true`, also without
`Accept: application/json`); the course with the most events (`from_iso`/`to_iso`); the covered
`{country:code}` routes (legacy redirects, legacy stream calendar) also with the code in upper case,
an unknown code (`zz`) and a language code (`en`); `/de/settings/password`, whose page c867e15 removed
(GET as HTML and JSON, and a PUT: the path reaches the fallback route); the API documentation
(`/docs/api`, `/docs/api.json`); the API fallback (`/api/parity-no-such-endpoint`, GET and POST); and
the public files listed under `exclusions.json` below. Every body is compared, HTML included.

A file served from `public/` carries `ETag` and `Last-Modified` from its mtime (tower-http ServeDir),
and the mtime is the checkout's: a fresh clone of the same commit differs from the reference bundle.
When both sides send exactly one ETag of that shape, the ETag compares without the mtime (its size
part stays strict) and `Last-Modified` compares by presence only (`serve-dir-mtime` in
`lib/diff.py`). Measured 2026-12-06: the reference's `robots.txt` copied with a new mtime gave
2 differences before the rule and 0 after it; the same file with one extra line gives the body and
the ETag size (`tests/test_diff.py`, `ServeDirMtime`).

`--read` also checks `/docs/api.json` of the right side against its `route:list`: an operation the
documentation names that the route list lacks fails the run (`lib/inventory.py`, `scramble_check`).

### ICS comparison

`text/calendar` on both sides goes through `lib/ics.py`: both bodies are unfolded and parsed,
VEVENTs are keyed by UID and compared as a set. An event on one side only is one difference
(`VEVENT[<uid>]`, "missing on right/left"); for shared events every property except `DTSTAMP`
is compared (`VEVENT[<uid>].DTSTART`, ...), which includes the contract fields UID, SUMMARY,
DTSTART, DTEND, LOCATION, URL, STATUS, SEQUENCE and also DESCRIPTION and IMAGE. Calendar level:
every VCALENDAR property except `PRODID` (calendar name, version), the VTIMEZONE TZID set and
each timezone's transitions. Values are semantic: parameters sorted and unquoted, TEXT unescaped,
folding removed. The corpus covers `/stream-calendar` with `meetup`, `my[]`, `country`,
`language` and `timezone` (valid, unknown, malformed, combined) and the legacy
`/{country}/meetup/stream-calendar`.

One exception to "one side only is a difference" (`ics-now-crossing`): the feed keeps an event
while `start >= now()` (a cancelled one while `start >= now() - 30 days`). When that boundary lies
between the start of the request that has the event and the end of the request that lacks it, the
event crossed `now` between the two requests, and the run reports an info entry instead of a
difference. Measured on 2026-12-02: a read selftest straddled 17:00 UTC and lost meetup-event-4138
(18:00 Europe/Berlin) on the later side in three calendar variants. The reverse direction (the later
request has an event the earlier one lacked), a boundary outside that span, and a floating DTSTART
stay differences (`tests/test_diff.py`, `IcsNowCrossing`).

### Image comparison

Raster images (`image/*`, not SVG) on both sides go through `lib/images.py`: detected format,
frame count, pixel size after EXIF orientation (exact), and a pixel tolerance on premultiplied
RGBA: mean absolute difference <= 3.0 (0..255) and at most 1 % of pixels off by more than 64.
Status, Content-Type and Cache-Control stay strict headers. Measured 2026-12-02 against the PHP
portal's real Glide output: a correct re-implementation with another encoder and resampler stays at
MAD <= 1.28 and outliers <= 0.039 %; a wrong crop anchor, stretching or ignored EXIF rotation
lands at MAD >= 16.5 and outliers >= 10.8 % (numbers per fixture in the module docstring). The
corpus requests `/img` and `/img-public` with the parameter set the meetup logos use
(`w=900&h=900&fit=crop&fm=webp`), for each fixture, a missing file, a `..` path, two dump media
paths and the logo fallback.

## The base database

`parity_base` is the quarantined dump and is never modified. The harness never opens a session on it:
`lib/db.py` refuses any statement against it, and the only thing that reads it is
`CREATE DATABASE … TEMPLATE parity_base`, sent over a connection to `postgres`. Postgres refuses that
statement while any other session is connected to the base. The harness then stops with exit 2 and
names the connected sessions by pid and `application_name` only (from `pg_stat_activity`), for example
`parity: result=ERROR parity_base is busy: … connected: pid=12647 application_name=psql. …`.
Its own psql sessions identify themselves as `application_name=parity-harness`.

## Schema diff (`--schema`)

Both sides are bare clones of `parity_base` (no harness fixtures). The left one is migrated by the
reference binary, the right one by the candidate (or the reference again in the calibration modes),
each with `migrate --force`, as a deploy of that release would migrate production. A binary runs in an
empty directory, so only the migrations and schema file compiled into it count, never a
`database/schema` file or `.env` of the tree it was built from. Logs: `<clone>-migrate.log` in the run
directory. If a `migrate` fails, the run ends with `result=FAIL reason=migrate-failed side=<name>`, exit 1.

Both databases are read from `pg_catalog` (`lib/schema.py`, `QUERIES`) and compared object by object:

| Class | Key | Compared |
|---|---|---|
| table | name | kind (plain/partitioned), persistence, row security |
| column | table.column | type (`format_type`), NOT NULL, default expression, identity, generated, collation if not the type default |
| column-order | table | relative order of the columns both sides have |
| index | table.index | full definition (`pg_get_indexdef`) |
| constraint | table.name | type and definition (`pg_get_constraintdef`: columns, referenced table, ON UPDATE/ON DELETE actions, deferrable, NOT VALID) |
| sequence | name | type, start, increment, min, max, cache, cycle, owning column |
| view, function, trigger, type, extension | name | definition (functions by md5 of the definition), enum labels, version |

One normalization: PG18 stores NOT NULL as a constraint (contype `n`) named `<table>_<column>_not_null`
when the column is created, and a renamed table keeps the old name. These constraints are keyed by
their column, and an auto-generated name (`*_not_null`, optionally followed by digits) compares as
`<auto>`. A hand-chosen name still compares.

A table missing on one side is reported once, with the number of objects it takes along (`children`),
instead of once per column and index. `schema-exclusions.json` lists the tables the diff leaves out,
each with its reason; it is empty today, since both sides run the same framework and keep their
bookkeeping in the same tables:

- `applies: both`: excluded wherever it exists.
- `applies: new-only`: a table the candidate adds under its own name. Excluded only while the reference
  has no table of that name; a collision with a reference table is reported as a difference
  (`collides-with-reference`).

An excluded table takes its columns, indexes, constraints and owned sequences along; the report lists
every exclusion with the sides it was present on and the number of objects it hid. An entry that
matched nothing is listed under `unexercised_exclusions` and does not fail the run. The calibration
modes apply no exclusion.

Summary line: `parity: mode=schema result=PASS|FAIL differences=N tables_left=… tables_right=…
excluded_tables=… excluded_objects=… unexercised_exclusions=… classes=<class>:<kind>[:<property>]=<n>,…`.
The run directory holds `report.json` (every difference with both values), `schema-left.json`,
`schema-right.json` (the full snapshots) and the two migrate logs.

`--schema-mutation-probe` picks its targets from the right clone's own catalog and plants:
drop a column no index, constraint or view uses; change a varchar column to `text`; set a default;
drop NOT NULL (two differences: the column and its NOT NULL constraint); drop an index that backs no
constraint; flip an FK's ON DELETE action; change a sequence's increment; add a table. As a negative
control for the normalization it also renames one auto-generated NOT NULL constraint, which must not
be reported. It passes when the reported set equals the planted set exactly.

## Scenario `compat-sanctum`

Tokens the PHP portal issued before the cutover stay in production and must keep authenticating. The
harness mints tokens exactly as the PHP portal's `laravel/sanctum` v4.3.3 did
(`HasApiTokens::createToken`, `generateTokenString`): plaintext = 40 random alphanumerics followed by
their `crc32b`, stored `token` = sha256 hex of the plaintext, bearer = `<id>|<plaintext>`,
`tokenable_type` = `App\Models\User` (no morph map), `abilities` = `["*"]`. No token prefix and no
global expiration, but a token's own `expires_at` is honored. The same rows (same ids, same hashes)
go into both clones, after the sentinel preflight. The plaintexts are never logged or written.

Every case calls `GET /api/user` on the reference and the candidate from the same source address and
diffs the responses with the normal rules and `accepted.json`:

| Case | Authorization | The reference must answer |
|---|---|---|
| `valid` | `Bearer <id>\|<plain>` | 200, that user |
| `valid#plaintext-without-id` | `Bearer <plain>` | 200 (Sanctum looks the hash up without an id) |
| `valid#future-expiry` | token with `expires_at` tomorrow | 200 |
| `valid#other-user` | token of a second user | 200, the second user |
| `valid#lowercase-scheme` | `bearer <token>` | 200 |
| `valid#comma-suffix` | `Bearer <token>, parity` | 200 (cut at the first comma) |
| `valid#after-other-scheme` | `Basic …, Bearer <token>` | 200 (the last `Bearer ` anywhere) |
| `valid#no-accept` | valid token, no Accept header | 200 |
| `wrong-secret` | right id, other plaintext | 401 |
| `secret-of-another-token` | right id, the other user's plaintext | 401 |
| `unknown-id` | id that does not exist, valid plaintext | 401 |
| `revoked` | token inserted and deleted again (Sanctum's revoke deletes the row) | 401 |
| `expired` | token with `expires_at` yesterday | 401 |
| `tokenable-not-a-user` | `tokenable_type` `App\Models\Lecturer` | 401 |
| `tokenable-missing` | user id that does not exist | 401 |
| `no-authorization` | none | 401 |
| `malformed#…` | `Bearer`, `Bearer `, `Basic …`, non-numeric id, empty secret, `Bearer 0`, `Token <token>`, `Bearer  <token>` (two spaces) | 401 |
| `wrong-secret#no-accept` | wrong secret, no Accept header | 401 (the PHP portal redirected 302 to `/login`, `docs/deviations.md`) |

Every case except `valid#no-accept` and `wrong-secret#no-accept` sends `Accept: application/json`.
Calibration: each case states the status the reference must return, and for a 200 the user id. A case
where the reference answers otherwise fails the run (`calibration_failures`), so a broken mint cannot
pass as "both sides said 401". After the requests the harness also compares, per token, whether
`last_used_at` was stamped (`db_differences`). Response bodies hold personal data, so stderr shows only
where a body differs; the values are in `report.json`.

Summary line: `parity: mode=compat-sanctum result=PASS|FAIL cases=N differences=N response_differences=…
db_differences=… calibration_failures=… accepted=… stale_accepted=… throttled=…`.

## Write parity (`--write`)

Plan DoD P5: every write path of the candidate leaves the same response, the same database state and
the same side effects (`api_changes`, broadcasts, webhook deliveries) as the reference.

### Write inventory and its gate

`write-inventory.json` classifies every write operation, grouped by domain:

- `routes`: every route of the candidate's `route:list` whose methods include POST, PUT, PATCH or
  DELETE. Each is in scope with an `operation` (the Inertia form routes carry `"trigger": "inertia"`
  and name their handler), or `"scope": "out"` with a `reason` (broadcasting auth, the workflow resume
  endpoint, and the routes P6 covers as MCP and OAuth flows).
- `get_writes`: GET routes that write (LNURL and Nostr login callbacks, the mobile login flow). The
  route list cannot tell them apart, so the inventory names them.
- `livewire` and `traits`: frozen. They were enumerated from the PHP portal's source while it was the
  reference (every public method of every component: 146 actions, 3 traits; remeasured 2026-12-04
  against its prod master 593480a). The scenarios still name these actions as the operations they
  cover, and the mapping (below) translates each into the app's request.

Keys match canonically (`lib/inventory.py`, `route_canon`): HEAD dropped, the methods sorted, every
path parameter reduced to `{}`, so the inventory keeps the spelling it was written with
(`{meetupEvent}` where the app says `{meetup_event}`).

The gate (`lib/write_inventory.py`, runs at the start of every write mode on the right side's live
route list) fails on an unclassified write route, on a stale entry (a route the app no longer has, or
one that is no write route there), a stale `get_writes` route, a duplicate, an entry without domain or
real operation/reason, an unknown domain or kind, a scenario that covers something that is no in-scope
write operation, a frozen section of another size than it was frozen at, and below the floor (92 write
routes, measured on c7d48cc). A new write route therefore stops every write run until it is
classified. The summary line gives the totals and stderr one line per domain (`operations`, `http`,
`livewire`, `with_scenarios`).

### Scenarios

`lib/write_scenarios.py` (with `lib/flow_scenarios.py` and `lib/mcp_scenarios.py`) defines the
scenarios. A scenario has an `id` (`<domain>:<name>`), the inventory keys it `covers`, a list of
`steps` (method, path, JSON body, the identity whose token is sent, the status the reference must
return, response keys that are random), the `tables` it may write, and `expect` (rows inserted per
table, tables that must stay untouched, the number of broadcasts and webhooks; `min:N` for a lower
bound). A path may refer to an earlier step of the same side: `{step:store:data.id}`.

Identities and fixtures come from the base data (`plan_context`): a meetup with RSVP enabled and a
creator without roles (owner), a user without relation to it (stranger), a token user for the
revoke flow, an open and a closed event, a city, lecturer and course. The fixture adds three
Sanctum tokens (minted as in `compat-sanctum`, plaintext never logged) and a webhook subscription
for `meetup` and `meetup-event` pointing at the local webhook sink, with a known secret stored
Laravel-encrypted with the `APP_KEY` of `parity.env` (`lib/laravel_crypto.py`). The fixture SQL is
literal text (fixed timestamps), so every clone gets the same bytes.

Each scenario runs on three fresh clones of `parity_base`: `_w<i>r` (the hash reference, never
served), `_w<i>a` (left) and `_w<i>b` (right). Each clone is first migrated by its side's binary
(`r` and `a` by the reference, `b` by the right app; `WriteRun.migrate_side`, log
`w<i><letter>-migrate.log`), as a deploy migrates production; a migrate that fails, or leaves one of the
four queue tables missing, fails the scenario (`<side>:migrate`). Then the fixture goes into all three
and their table hashes must match before anything is sent. The left app gets its steps and drains its
queue (`queue:work database --stop-when-empty`), then the right app does the same. Each side's time
window runs from its first request to the end of its drain.

### What is compared

- Responses: status, headers and body with the read-mode rules. Timestamps inside the side's window
  become `<now>`; declared random keys (a new webhook secret) are dropped.
- DB state (`lib/dbstate.py`): a whole-table hash finds the touched tables; per-row hashes against
  the reference clone give inserted, updated and deleted rows. Inserted rows are paired by primary
  key; when the ids differ that is one `id-allocation` difference, and foreign keys and morph ids
  (`api_changes.resource_id`, `media.model_id`) are translated through the id map before the rows
  are compared. Tables without a primary key compare as multisets. Normalizers, each with its reason
  in the report: timestamps in the window, new uuids, Sanctum token hashes, encrypted secrets,
  `remember_token`, CipherSweet `nacl:` values (re-encrypted with a fresh nonce on every save; the
  blind indexes still compare strictly), and the guest RSVP key `anon_<session>|`. Excluded:
  `sessions`, `cache`, `cache_locks`, `migrations`, `job_batches` and the queue tables; the queue
  compares after the drain as pending and failed jobs, (job, queue[, exception class]) lists, the job
  being the payload's `displayName` when the app sets one, else its `job` type. Any other table a side
  has and the reference clone lacks is reported (`db:schema`, `extra-tables`).
- Broadcasts: the apps' `reverb` driver posts to `/apps/<app id>/events`; the harness points both
  sides at a local sink (`lib/sinks.py`, port 8021) with their own app id and compares name, channels
  and data in order. A lone string `channel` (the Pusher API's form for one channel) compares as
  `channels: [channel]`; both keys, or a non-string `channel`, compare raw.
- Webhooks: the webhook job refuses anything but https to a public address, so the sink listens with
  TLS on `203.0.113.10:8443` (TEST-NET-3, added to the namespace's loopback; it never routes anywhere)
  with a throwaway CA generated per run that only the apps trust (`SSL_CERT_FILE`). The sink compares
  headers and body; the `X-Portal-Signature` is verified against the known secret and becomes
  `<valid>`/`<invalid>`. A side effect that arrives outside a side's window is a calibration failure.
  A right side that dispatched nothing fails as a `webhook` `count` difference; calibration only checks
  the reference's count.

Calibration: the reference must return each step's expected status, write only declared tables (plus
`api_changes`, `webhook_deliveries`, `webhook_subscriptions`, `personal_access_tokens`, `media`),
insert the expected rows, produce the expected broadcasts and webhooks with valid signatures, and
leave no job in the queue and none failed. A scenario that fails its calibration fails the run, so
"both sides wrote nothing" cannot pass.

Before a scenario runs, every step's concrete path is matched against the right side's
`route:list --json`. A scenario the candidate has no route for is `NOT-IMPLEMENTED` (exit 3 when no
scenario failed), never a crash and never a pass.

Summary line: `parity: mode=write|write-selftest result=PASS|FAIL|NOT-IMPLEMENTED scenarios=N passed=…
failed=… not_implemented=… differences=… response_differences=… db_differences=…
side_effect_differences=… calibration_failures=… elapsed_s=…`. stderr shows where a difference
is, never its value (bodies hold personal data); values are in `report.json`.

### Per-side base directories

No app writes into the reference bundle or the candidate's tree (the candidate's
`storage/app/public` may hold the prod media copy). laravel-rust resolves every disk root and
`storage_path()` against `APP_BASE_PATH`, so each side runs from `<run>/app-base/<name>`, which links
every entry of its tree except `storage`, `.env` and `public` (`lib/storage_roots.py`, `app_base`):

- `storage` is a fresh per-side tree with the run's Passport key pair linked in; `LARAVEL_STORAGE_PATH`
  points there as well.
- `.env` is left out: every setting comes from the process env.
- `public` is a real directory linking the tree's entries except `bitfest`, which links the tracked
  deck (see "The reference").

Guard: the top-level entries of both trees' real public disks are listed before each scenario and
compared after it; a change ends the run (exit 2) and names the tree.

### Uploads

A step may carry `files: {field: fixture}`; it goes as `multipart/form-data` (fixed boundary) with
the step's JSON body as form fields. Fixtures (`write.upload_fixtures`): `logo.png` 800x600 and
`avatar.jpg` 640x640, drawn by the image comparison's scene, identical in every run. Scenarios:
`meetups:logo` (`POST api/meetup/{meetup}/logo`, also 403 and 422), `courses:logo` and
`lecturers:avatar` (store, upload, 403). Compared beyond response and DB:

- `media` rows like every other table; the app stores `php` + 6 random characters as `file_name`
  (kept from the PHP portal, whose names were PHP upload temp names), normalized when new
  (`db-random-columns`); in an upload step's response the same name in storage URLs becomes `<upload>`.
- Files of each side's public disk (`write.file_differences`): the same paths (media ids
  translated through the id map, temp names normalized); originals byte-equal (sha256);
  `conversions/` and `responsive-images/` within the read mode's image tolerance (`lib/images.py`).
- Calibration `expect.files`: the number of files the reference wrote (`min:2` = original plus at least
  one conversion).

### Leaders

Fixture users `owner`, `stranger`, `candidate`, `board` and `service_owner` get a test Nostr identity:
`users.nostr = npub(secret_from_label(<name>))` (`lib/secp256k1.py`, `write_scenarios.test_npub`).
`meetups:leaders` appoints the candidate by npub (201, twice), checks 403 for a stranger, 422 for a
malformed npub, 403 for demoting the creator, and demotes the candidate. `meetups:leaders-new-account`
appoints an npub without an account: the app creates the user with a random 10-character name; that
name is normalized for inserted `users` rows only (`db-random-on-insert`), and `name`/`avatar` of that
response are random keys.

### Semantic steps: logins and forms

The scenarios were written against the PHP portal's Livewire components; the mapping
(`write-new-mapping.json`, below) translates each such step into the app's Inertia request, and both
sides run that same request. These steps compare the outcome (`lib/semantic.py`, `lib/session.py`):
each yields a synthetic response on both sides, status 200 (done), 422 (validation errors), 401 (login
refused) or the HTTP error status, and a JSON body with `ok`, `redirect`, `redirect_segments` and the
sorted error keys. DB state, side effects and queue lists compare as for every scenario.

- `login` (`flow` `nostr` or `lnurl`, `as` a key label): a cookie-jar session logs in with the test
  key of the label, as the mapping's `login` entry describes. Nostr: GET the login page, read the
  challenge from the Inertia page object, sign a kind 22242 event with that `challenge` tag (BIP340),
  post it. LNURL: `k1` from the page object, the "wallet" (another source address) calls
  `GET /api/lnurl-auth-callback` with a DER signature over the k1 bytes and the compressed key, the
  browser calls `/auth/complete-lightning/{k1}`. Compared: status of the login page, callback and
  completion, the redirect path, whether the session ended logged in, and the page after the redirect.
- `livewire` (`as`, plus the PHP portal's `page`, `component`, `updates`, `calls` as documentation):
  the mapping's request for the step in that user's session (logged in by Nostr first if needed).
  The scenario fields `component`, `updates` and `calls`, and the extras `old_error_prefix`,
  `old_html_errors`, `follow_dispatch` and `component_data`, described what the PHP portal ran; the
  harness no longer reads them.
- `visit` (`as`, `path`, `referer`): a plain GET in that user's session (logged in by Nostr first), the
  same request on both sides, so it needs no mapping. Compared: the status and the redirect path. For
  GET routes that write for a signed-in user: `navigation:lang-country-switch` switches the owner to
  `pl-PL` (`users.lang_country`) and tries a value outside the allowed list, which only redirects back.
- `sql`: a statement the harness runs on the side's clone, the same text on both sides. Uses:
  `admin:webhooks` gives the logged-in `board` user the first board npub of the app (`src/board.rs`,
  `MEMBERS`), because the board gate compares `users.nostr` with that list and no test key can sign for
  a real board member; `settings:livewire-delete-user` gives the candidate a password the form asks
  for; `meetups:retired-slug` puts the `meetup_slug_redirects` row a slug rename leaves behind.
- `browser` (`as`, `method`, `path`, `form`, `guest`, `handoff`): the same plain (or form-encoded)
  request on both sides in that user's session, for routes a page's script calls (the mobile confirm,
  the signer callbacks). It needs a route on the right side (the write gate checks it like a JSON
  step). `handoff: true` reads the app's deep link from the answer and compares only its shape and
  whose token it is (`token_user`: the token's `/api/user` id), never the token.

Extras of a `livewire` step (`lib/semantic.py` docstring, unit tests in `tests/test_flow_steps.py`):

- `nostr_event` (`as`, `content`, `tamper`, optional `challenge`): `{nostr-event}` in the body (or a
  path) becomes a kind 22242 event signed at send time over the challenge the mapping's `challenge`
  path reads from the page. Events are never in the plan, so a long run cannot make them stale.
- `wallet` (a key label): the LNURL wallet answers the k1 the mapping's `wallet_from` path reads; the
  callback status is compared as `wallet`.
- `handoff: true`: the page the mapping's `follow` names is read for the mobile deep link as above.
- `guest: true`: the label's session is not signed in first (the login and mobile pages).

A scenario's `expect.failed_jobs` (`[[job, queue, exception], ...]`) is the exact list of jobs the
reference must fail; any other failed job of the reference is a calibration failure.

The test keys were checked against the PHP portal's own libraries (2026-12-02): `eza\lnurl\auth()`
accepts the ECDSA signature and rejects one over another digest, swentel nostr-php `Event::verify()`
accepts the event and rejects it with changed content, `Key::convertPublicKeyToBech32()` gives the same
npub (`tests/test_write_followups.py`, `TestKeys`).

Scenarios: `auth:nostr-login` (existing user; tampered event refused), `auth:nostr-login-new-account`,
`auth:lnurl-login` (new account; the login key is stored and burned), `services:livewire-create`
(missing name, no URL, created, and once more with a 300-character URL), `services:livewire-edit-delete`
(403 for a stranger, edit and delete by the creator), `meetups:dashboard-my-meetups`,
`settings:api-tokens`, `tags:picker-create` (too short, created, duplicate in another case),
`admin:webhooks` (403 without board, approve, reject, revoke two subscriptions created through the API),
`navigation:lang-country-switch` (`visit` steps), `cities:meetup-form-choose-city` (the meetup forms'
OpenStreetMap search and pick: too short, created, a hit index the search did not return, the same place
again selects it, a name the country already has waits for the duplicate confirmation),
`meetups:retired-slug` (a retired slug: 301 with the query kept, the event page answers 200 under any
slug, the API resolves it directly; then a redirect is planted on the first meetup
`/api/btc-map-communities` lists, and the list is read: a community is keyed by its oldest slug),
`course-events:livewire-add-city` (the course date form's OpenStreetMap search; too short, the stub's
street row filtered out so index 1 is no hit, the pick creates the city with its OSM reference, the same
name in lower case selects it again). `cities:livewire-create` sends the place-picker pick the city
forms take their coordinates from: typed coordinates without a pick and a pick at 0/0 are refused;
`cities:livewire-edit` step `enrich-osm` moves a city by a pick.

The URL fields of the meetup, meetup-event, course-event, lecturer and service forms take up to 2048
characters (signal 510). `meetups:store-update`, `lecturers:store-update`, `course-events:store-update`,
`meetup-events:store`, `meetup-events:update` and `services:livewire-create` send a 300-character URL
(accepted) and, where the API takes it, a 2050-character one (422).

The meetup forms' city search calls Nominatim. Write runs start a stub on 127.0.0.1:8022 inside the netns
(`lib/sinks.py`, `NominatimStub`) and point both sides at it with `NOMINATIM_URL`; it answers every `/search`
with a settlement named like the query (its `osm_id` is derived from the name, so the same query is the
same place) and a street the forms filter out.

Flow scenarios (`lib/flow_scenarios.py`): `auth:login-lightning` (poll before and after the wallet
answered, reset), `auth:login-request-challenge`, `auth:mobile-lightning` (mobile page, wallet, deep link
with a token of the new account), `auth:mobile-signed-in` (confirm twice, switch account, confirm signed
out), `auth:mobile-nostr-challenge`, `auth:mobile-token`, `auth:mobile-signer-callbacks`,
`auth:check-auth-error`, `auth:logout` (web logout and the verify-email page's button),
`settings:livewire-profile-page` (name, timezone, privacy hint; the removed password page for a fresh
client and for the signed-in owner, and its PUT), `settings:livewire-delete-user` (the confirmation
word, wrong then trimmed lower-case; the candidate first gets one row in each table its deletion purges:
a Sanctum token, Passport access, refresh, auth and device codes, a login key, a badge, a role and a
permission, and all nine must be gone), `settings:livewire-link-identity` (wrong intent, missing
acknowledgement, key added), `settings:livewire-link-identity-merge` (the candidate merged into a new
Lightning account), `webhooks:livewire-settings`, `tags:livewire-moderation` (approve, reject, edit,
feature, reorder, move; saves with `editLocale` `cs` and a crafted `xx`), `meetups:livewire-create`,
`meetups:livewire-edit` (form and leaders), `meetups:livewire-edit-slug` (reserved and taken slug
refused, a typed slug slugified, BTC Map read after the edit, the old slug redirects and resolves on
the API, taking it back retires the other one), `meetup-events:livewire-save`,
`meetup-events:livewire-cancel-delete`, `meetup-events:livewire-landingpage-delete`.

### MCP and OAuth (`mcp-oauth`)

`lib/mcp_scenarios.py` holds the domain: the JSON-RPC protocol (initialize, notifications, ping, the
lists, unknown methods and tools, 401, GET/DELETE 405; `protocol-headers`: a foreign `Origin` and the
`MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` headers checked against the body; JSON-RPC errors
with their HTTP status), at least six `tools/call` steps per tool of `src/mcp/tools.json` (owner,
stranger, missing and wrong arguments, unauthenticated; the super-admin tools also as a non-admin, and
the forbidden fields `password` and `remember_token`), and the OAuth server (registration,
authorization code with PKCE, consent and deny, the error paths, token errors, the device grant, the
transient `laravel_token` cookie, and tokens issued before the clones forked).

Step keys beyond the plain HTTP step:

- `mcp: true`: the body is JSON-RPC; each `result.content[].text` that is JSON is parsed in place
  before the comparison (`response-mcp-text`), so the timestamp and random-key rules reach into tool
  results. A reference descends into such a text: `{step:create:result.content.0.text.id}`.
- `headers`: extra request headers, applied last (e.g. `Accept: application/json, text/event-stream`).
- `bearer`: a reference to a token an earlier step issued (`{step:token:access_token}`), sent as
  `Authorization: Bearer`.
- `random_headers`: response headers compared by presence, not value (`mcp-session-id`,
  `response-random-headers`).
- `random_target`: the resolved request target may carry a client an earlier step registered; its
  uuid or 80-hex id becomes `<random>` before the targets are compared (`response-random-target`).
- A tool result that is a QueryException text (`Anlegen fehlgeschlagen: SQLSTATE[...] (Connection:
  pgsql, ... SQL: ...)`) names the clone database and binds the side's own timestamps; the database
  becomes `<database>` and a timestamp inside the side's window `<now>` (`response-mcp-query-exception`).
- A JSON body string that is exactly one reference becomes the referenced value with its JSON type;
  a reference inside a longer string is substituted as text.

Semantic kinds (both sides run the same flow, compared as a synthetic JSON outcome):

- `oauth` (`as`, `client`, `redirect_uri`, `action` approve/deny/device-approve/device-deny, optional `exchange`,
  `tamper`, `query`): GET `/oauth/authorize` with PKCE S256 and scope `mcp:use`, read the consent
  tokens (the Inertia props `csrfToken`/`authToken`), post the answer (`_method=DELETE` for deny). With
  `exchange`: the code goes to `/oauth/token`, the access token calls `/mcp`, the refresh token is
  redeemed, the new token calls `/mcp`, the old one must be refused, and the used refresh token is
  replayed (refused). Compared: statuses, what the consent page shows (client name, scope descriptions,
  a 16-hex SHA-256 prefix of the signed-in email and whether it reads as an address rather than
  ciphertext; the address itself never lands in a report), the redirect with the code masked
  (`<code>`), token responses with tokens masked (`<token>`) and `expires_in` in whole minutes, and
  the MCP results.
- `oauth-seeded-token` (`mcp`): needs the scenario key `seeded_token` (`as`, `redirect_uri`). Before the
  clones are compared, the reference runs on a fourth clone of its own (`_w<i>s`), registers a client
  and issues an access and refresh token for the label; that client's `oauth_*` rows are copied into the
  hash-reference and both side clones and the fourth clone is dropped. The step then sends `mcp` with
  that access token, redeems the refresh token, sends `mcp` with the new and with the old access token,
  and replays the refresh token. The tokens are held in memory only, never reported.
- `transient` (`as`, `mcp` the JSON-RPC request): POST `/oauth/token/refresh` in the user's session, then `/mcp` with the
  `laravel_token` cookie: with the session's XSRF token, without a CSRF header, and with a wrong one.

DB state: the 80-hex ids of `oauth_auth_codes`, `oauth_access_tokens`, `oauth_refresh_tokens` and
`oauth_device_codes` and the uuid of `oauth_clients` are random; such rows pair by content, not by
key, and differing keys are no `id-allocation` (`db-oauth-random`). `access_token_id` of a refresh
token and a device `user_code` are random columns. Expiry columns become `<now+Ns>` when they are
the side's window plus the Passport lifetime (access 8 h, refresh 14 d, codes 600 s).

Both apps need the same Passport key pair, so an access token either side signs verifies on both: a
throwaway RSA pair is generated once per run under `.work/runs/<stamp>/passport-keys/` (mode 600) and
linked into every side's storage (`lib/storage_roots.py`, `passport_key_dir`); the keys are never
printed. The well-known metadata documents are read-mode corpus entries (`lib/corpus.py`).

### Mapping (`write-new-mapping.json`)

The app's request for each semantic step, on both sides. `null` (or a missing step) means the app has
no request for it: the scenario is `NOT-IMPLEMENTED`, never skipped. The write gate fails when a
scenario with Livewire steps has no key (write `null`), when a key names no such scenario, when a
non-null entry lacks one of the scenario's Livewire steps, or when `login` lacks `nostr` or `lnurl`.

```json
{
  "login": {
    "nostr": {"page": "/login", "challenge": "props.nostrChallenge",
              "submit": {"method": "POST", "path": "/login/nostr", "field": "signed_event"}},
    "lnurl": {"page": "/login", "k1": "props.k1",
              "callback": "/api/lnurl-auth-callback", "complete": "/auth/complete-lightning/{k1}"}
  },
  "scenarios": {
    "services:livewire-create": {
      "no-url":   {"page": "/de/service-create", "method": "POST", "path": "/de/service-create",
                   "body": {"name": "Parity Service", "type": "other"}},
      "missing-name": {"...": "one entry per Livewire step id of the scenario"},
      "create":   {"...": "..."}
    },
    "admin:webhooks": {
      "approve": {"page": "/de/admin/webhooks", "method": "POST",
                  "path": "/de/admin/webhooks/{step:store-a:data.id}/approval", "body": {}}
    }
  }
}
```

- `login.nostr`: `page` is GET in the session; `challenge` is a dotted path into the Inertia page
  object (`data-page` attribute or `<script data-page>` element); the signed event is posted as JSON
  under `field` with `X-Inertia`, `X-Inertia-Version` and `X-XSRF-TOKEN` from the `XSRF-TOKEN` cookie.
  Success = a redirect.
- `login.lnurl`: `k1` from the page object; the callback gets `tag=login&k1&sig&key`, then GET `complete`.
- `scenarios.<id>.<step id>`: optional `page` (GET first: Inertia version, CSRF cookie), then `method`
  `path` `body` as an Inertia request. `{step:<id>:<path>}` works in `path` and in body strings, as in
  the scenario. A redirect is followed once with `X-Inertia`; `props.errors` of that page are the
  validation errors (non-empty: 422). A 4xx/5xx status is the outcome status. A 302/303 back to the
  step's `page` path (query ignored) counts as no redirect: it is the form staying on its page; a
  redirect anywhere else still compares.
- Extras: `body_from` (a dotted path into the page whose object the form starts from, as `useForm(props)`
  does; `body` overrides fields), `challenge` (where a `nostr_event` reads its challenge), `error_keys`
  (`{form key: scenario key}` where the scenario's Livewire property has another name than the form
  field), method `GET` (an Inertia visit without a body whose page later steps without `page` use),
  `follow` and `wallet_from` (see the step extras above), `keep_redirect: true` (a redirect to the page's
  own path with another query is a real redirect, e.g. the mobile switch-account back to
  `/auth/mobile?...`). An Inertia 409 with `X-Inertia-Location` counts as the redirect it hands the
  browser. `writes` is a note for the reader.

The session driver sends the app's current Inertia asset version: with built assets
(`public/build/manifest.json`) the version is the manifest hash and a GET visit without it answers 409,
so a first visit without a known page is retried once with the version the 409 names, as a browser that
loaded the HTML document would send it.

### Not covered yet, and why

`--write-inventory` on 2026-12-06 (reference c7d48cc): `in_scope_write_operations=157
operations_with_scenarios=107`. The 107 are the operations a scenario names in `covers`: the plain HTTP
routes and the frozen Livewire actions. The other 50 are the app's Inertia form routes; scenarios reach
them through the mapping of the Livewire action they replace, not by name. Matched statically against
the mapping's paths (2026-12-06), 49 of the 50 are a mapping step's request. The out-of-scope entries
carry their reason in `write-inventory.json`. What the scenarios still do not reach:

- `DELETE {country}/settings/link-identity/proof`: no mapping step and no scenario step sends it.

- LNURL login of an existing user (needs a CipherSweet blind index of a test key in the fixture); the
  scenarios log in by LNURL only as a new account, existing users by Nostr.
- E-mail flows: the app ships without mail transport (console decision 2026-12-03), so the verification
  e-mail and its resend are out of scope.
- `meetup-events:livewire-landingpage-delete` deletes the leader's own event only: the PHP portal's
  `deleteEvent` asked only whether the caller leads the page's meetup and never matched the event
  against it, so a scenario for the other cases would have pinned that hole while the PHP portal was the
  reference. The app refuses both (`meetup_event_forms::destroy`: `authorize`, `belonging_to`); a
  scenario for them is a follow-up.
- The Nostr console and scheduler commands have no HTTP surface: the Rust tests cover them (plan
  `test-strategy.md`, row "`Console/` (162), `Jobs/` (20), `Notifications/` | port").
- `tags:livewire-moderation` runs only when the app names a tag editor npub (`src/tags.rs`, `EDITORS`);
  without one the scenario is not planned and `operations_with_scenarios` drops by its seven tag actions.

`accepted.json` holds no write entry. The differences the PHP comparison accepted are documented in
`docs/deviations.md`.

## Unit tests

```sh
python3 -m unittest discover -s tools/parity/tests
```

They need no database and no apps. They cover the diff rules, each normalizer (the dropped shape and
the shape that still diffs), the mutation planter, the route-inventory gate on laravel-rust's route
shape with canonical matching and the shipped exclusions (`test_inventory.py`), `accepted.json`
matching, the `--only` filter and the verdict, the schema diff with its normalization, exclusions and
mutation planner, the Sanctum token minting, case list and calibration, the base-database guard and the
busy-base message, the app env from `parity.env` and the fail-closed missing keys (`test_startup.py`),
the reference store (`test_reference.py`), the event-level ICS diff, the image diff and fixtures
(`test_ics.py`, `test_images.py`), the corpus coverage (`test_corpus.py`), and the write mode: the
write-inventory gate with its frozen section and the shipped inventory against the scenarios
(`test_write_inventory.py`), the DB-state diff with pairing, id maps and normalizers (`test_dbstate.py`),
route matching, step references, side-effect views, signature check, calibration and probe verdict
(`test_write.py`), and the Laravel encrypter against PHP reference values, the session payload edit and
both sinks (`test_laravel_crypto.py`). The write follow-ups: the migrate step, the queue summary,
`PARITY_NEW_ROOT`, per-side base directories with the tracked bitfest deck and the shared Passport pair,
the storage guard, multipart, upload temp names, file comparison, random-on-insert names and the test
keys with PHP-verified vectors (`test_write_followups.py`), the session driver, Inertia page parsing,
semantic outcomes and the mapping gate (`test_semantic.py`), and run rotation (`test_rotation.py`). The
MCP/OAuth scope: references into tool results, typed body references, bearer and step headers, MCP text
expansion, random headers, the masked OAuth outcomes, the random-key pairing and expiry normalization of
the `oauth_*` tables, and the six-calls-per-tool coverage (`test_mcp_oauth.py`).

## Reports and data

All run data stays in `tools/parity/.work/` (mode 700, gitignored; `run.sh` refuses to run
if it is not ignored). Each run writes `.work/runs/<UTC stamp>-<mode>/`:

- `report.json`: the reference and candidate it measured, differences, accepted, info, stale and
  unexercised accepted entries, inventory summary, egress facts, the normalizations in force with their
  reasons, the names (never values) of the `parity.env` keys that reach the apps
- `captures.jsonl`: every request pair with status, headers and base64 body
- `corpus.json`, `routes.json` (the right side's `route:list`), and one log file per app
  (`reference.log`, `candidate.log` or `reference-b.log`; `w<i>-a.log`, `w<i>-b.log` in the write modes)

The last stdout line is the summary (`parity: mode=… result=… reference=<sha>`). The first 25
differences also go to stderr.

## Files you edit

- `accepted.json`: approved differences, empty today. Each entry has `route` (glob over the
  route-list key, e.g. `GET|HEAD api/user`, or a list of globs when one decision covers several
  routes; then every glob the corpus exercises needs its own hit, else the entry is stale and
  the report names the idle globs in `stale_routes`), `where` (`status`, `header:<name>` or `body`),
  `path` (JSONPath or ICS/image path; `[*]` = any array index or ICS key such as `VEVENT[<uid>]`,
  never a quoted JSON key), `reason` (saying who approved the deviation: the owner or the
  console), and `approved` (YYYY-MM-DD the deviation was approved). Two optional fields narrow
  an entry: `when` (request headers, glob or `null` for absent) and `left`/`right`
  (exact reported values). An entry is *exercised* when the run's corpus holds a request it
  applies to. An exercised entry with 0 hits is stale and fails `--read`. An entry the corpus
  never reaches is listed as unexercised and does not fail the run. Set-Cookie differences come in two
  kinds: the cookie form (names and attributes, path `""`) and the Max-Age values per cookie
  (path `max-age`, tolerance 2 s), so an entry accepting the form never accepts another lifetime. `--selftest` and
  `--mutation-probe` apply no accepted entry. `write_entries` is the same for `--write` only, one scenario
  at a time: `scenario`, `where`, `reason`, `approved`; with `step`, `where` is that step's response part
  (`status`, `header:<name>`, `body`, `target`), without it the difference's own `where` (`db:<table>`,
  `broadcast`, `webhook`, `queue:<part>`); optional `kind`, `path` (absent = any), `left`/`right` and
  `approved_by`. Accepted differences move to the scenario's `accepted` list in `report.json`; an entry
  whose scenario ran without a hit is stale and fails the run, one naming an unknown scenario stops it
  before the first scenario.
- `schema-exclusions.json`: tables `--schema` leaves out, each with a reason (see Schema diff).
- `exclusions.json`: in-scope routes of the candidate not in the corpus, each with a reason. The scope
  is every GET route (the `ANY` fallbacks included) plus the non-GET API, MCP and OAuth routes. An entry
  names one `route` or a `routes` list that shares one reason. The gate fails on routes that are
  uncovered and not excluded, on stale exclusions, on routes that are both covered and excluded, on a
  key that matches two routes, and below the floors (62 API routes, 116 GET routes, measured on
  c7d48cc). `vendor/blade-flags/{flag}`, `robots.txt`, `img/einundzwanzig.png` (the file wins over the
  `img/{path}` Glide route) and `bitfest/{path}` (the static Bitfest build, sampled per file type from the
  tracked `public/bitfest`, plus a missing file) are files the app serves from `public/` without a route
  (`lib/inventory.py`, `STATIC_ROUTES`).
- Normalizations live in `lib/diff.py` (`NORMALIZATIONS`, each with its reason). Each one
  drops only its documented shape, and a unit test shows that another value still diffs.

## No-egress guarantee and its limits

What is guaranteed. Everything runs in a fresh user, network, mount and pid namespace whose
only interface is loopback. `lib/netns-enter.sh` mounts an empty tmpfs over the sockets of
systemd-resolved, nscd and avahi, because unix sockets cross network namespaces and nss-resolve
would otherwise resolve names and send DNS queries from inside. The apps reach Postgres only
through a unix-socket bridge that `run.sh` starts on the host side. Before every run,
`lib/egress.py` measures the following and aborts if any check fails:

- the only interface is `lo`
- no route leaves `lo`
- TCP connects to the resolv.conf nameservers and to 192.0.2.1:443 fail
- `example.org` does not resolve
- the host's 127.0.0.1:5432 is not reachable

The report also counts egress-looking lines in the app logs (`egress_log_lines`).

Limits:

- Other filesystem unix sockets are not masked (for example `/run/dbus/system_bus_socket`,
  a docker socket). A process in the namespace could ask a host daemon to reach the network for it.
  The apps under test do not do this today, and no check proves it.
- The mount namespace shares the host filesystem. The apps can read and write whatever the
  invoking user can.
- The checks are a snapshot taken at start, not a packet capture. `egress_log_lines` is a
  heuristic over log text.
- Postgres runs on the host (in docker), so the data leaves the namespace, but not the machine.
