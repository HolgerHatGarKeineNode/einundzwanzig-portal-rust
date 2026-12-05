# Parity harness

Compares OLD (the PHP portal, `php artisan serve`) with NEW (this Laravel for Rust
app, its release binary) response by response. Both run against their own clone of
the sanitized production dump. Strategy and diff rules:
`docs/plans/2026-12-01T2239-php-to-rust-migration/test-strategy.md`, section 1.
The plan files are gitignored, so they exist only on the machine that holds the plan.

The harness sends the same corpus request to OLD (left) and NEW (right). It then
diffs status, headers and body. Every difference is reported unless the owner
approved it in `accepted.json`, and an approved one is still listed in the report.

## Prerequisites

- Tools on `PATH`: `php`, `psql`, `socat`, `unshare`, `python3` (3.10 or newer), `ip`, `git`,
  and Pillow with WebP support for `python3` (image fixtures and the image diff).
  `run.sh` checks for them and exits 2 if one is missing.
- Unprivileged user namespaces enabled (`unshare --user --map-root-user` must work).
- The parity Postgres (docker container `parity-postgres`, listening on 127.0.0.1:5433)
  holding `parity_base`, the restored and sanitized dump (plan P1, gate G0). Each run
  creates two databases from it with `CREATE DATABASE … TEMPLATE` and drops them at the end.
- The OLD checkout at `../einundzwanzig-portal` (set by `PARITY_OLD_ROOT`). Its `.env` must hold
  `APP_KEY` and `CIPHERSWEET_KEY`. The harness reads those two values at run time and
  never prints or writes them. It also mirrors `SESSION_LIFETIME` into NEW (see "NEW's settings come
  from OLD" below).
- For `--read`, `--schema` and `--scenario compat-sanctum`: a NEW release binary. The default path is `target/release/einundzwanzig-portal-rust`
  (`cargo build --release`); a binary at another path is passed with `--new-binary PATH`.
- Configuration: on its first run, `run.sh` copies `parity.env.example` to `.work/parity.env`.
  Edit the copy, not the example. NEW additionally gets `CACHE_STORE=memory` and
  `SESSION_DRIVER=memory` (`lib/servers.py`, `start_new`). Its database stores expect
  timestamp columns that the PHP-shaped `cache` and `sessions` tables lack. Production keeps
  both in Redis, which the namespace cannot reach. OLD keeps the `database` drivers from
  `parity.env`.

## Modes

Start the harness through `run.sh`, never through `harness.py` directly. Pass exactly one mode:

| Command | What it does | Passes when |
|---|---|---|
| `tools/parity/run.sh --selftest` | OLD against OLD, two clones, full corpus | `result=PASS differences=0` |
| `tools/parity/run.sh --mutation-probe` | like `--selftest`, but the right side sits behind a proxy that plants 7 differences (location, decimal, drop, field, ics-dtstart, ics-drop, image-size) | exactly those 7 are reported: `planted=7 … matched=7 missed=0 unexpected=0` |
| `tools/parity/run.sh --inventory` | route-inventory gate only: OLD `route:list` against corpus + `exclusions.json` | `result=PASS` |
| `tools/parity/run.sh --read` (default) | OLD (port 8001) against NEW (port 8002) | `differences=0`, every covered public GET route actually exchanged (`unsent_routes=0`, `requests >= floor`), no stale accepted entry, no 429 |
| `tools/parity/run.sh --schema` | schema of a bare `parity_base` clone against an empty database NEW migrated (`migrate --force`) | `result=PASS differences=0` (after `schema-exclusions.json`) |
| `tools/parity/run.sh --schema-selftest` | bare `parity_base` clone against a second one | `result=PASS differences=0` |
| `tools/parity/run.sh --schema-mutation-probe` | bare clone against a clone with planted schema mutations (see below) | every planted difference reported and nothing else: `missed=0 unexpected=0` |
| `tools/parity/run.sh --scenario compat-sanctum` | tokens minted the way OLD mints them, sent to OLD and NEW (see below) | `differences=0 calibration_failures=0`, no stale accepted entry, no 429 |
| `tools/parity/run.sh --write-inventory` | write-inventory gate only: OLD write routes and Livewire actions against `write-inventory.json` | `result=PASS` |
| `tools/parity/run.sh --write [--scope DOMAIN]` | write scenarios, OLD against NEW (see Write parity) | every scenario `PASS`: response, DB-state and side-effect differences 0 |
| `tools/parity/run.sh --write-selftest [--scope DOMAIN]` | write scenarios, OLD against OLD | every scenario `PASS`, `differences=0 calibration_failures=0` |
| `tools/parity/run.sh --write-mutation-probe` | `meetup-events:store` OLD against OLD, 7 differences planted into the right side's DB, side effects and response, plus a negative control | exactly those 7 reported, the control not: `planted=7 reported=7 missed=0 unexpected=0 control_reported=0` |

Options:

- `--only GLOBS`: comma-separated globs over the route URI, for example
  `--only api/meetups,api/cities` or `--only 'api/meetup*'`. Only the selected corpus requests
  are sent and diffed. The inventory gate still runs on the full corpus and logs its totals,
  and the summary line adds `only=… selected_routes=… selected_public_get_routes=…`.
  A glob that selects no corpus request is an error (exit 2), so a typo cannot pass by
  comparing nothing. With `--mutation-probe` the filter may leave fewer than 7 plantable
  responses, and the probe then fails.
- `--new-binary PATH`: the NEW binary for `--read`, `--schema` and `--scenario`. A relative path is resolved against the directory
  you call `run.sh` from. A missing or non-executable binary ends in `result=NOT-IMPLEMENTED`, exit 3.
- `--keep`: keep the clone databases (`parity_run_<stamp>_a|_b`, `_n` for the database NEW migrates in `--schema`) for inspection. Every run
  starts by dropping clones whose name stamp is more than 24 hours old (left behind by a killed run),
  so a kept clone survives at least that long and a concurrently running harness is never touched.
- `--workers N`: parallel exchanges (default 4).
- `--scope DOMAINS` (write modes): comma-separated domains of `write-inventory.json`, e.g.
  `--scope meetups,auth`. An unknown domain is an error (exit 2).
- `--ids IDS` (write modes, with `--scope`): only these scenario ids of the scoped domains,
  comma-separated, for iterating on a few scenarios (`--write --scope auth --ids auth:logout`). An id
  the scope does not contain is an error (exit 2). The gate still checks the whole inventory.
- `PARITY_WRITE_OUTCOMES=1` (environment, write modes): writes `w<n>-outcomes.json` per scenario into the
  run directory with each semantic step's synthetic outcome on both sides (status and the compared body:
  tokens and codes are already masked there). An equal outcome is only worth something when it says
  what the step claims, e.g. a `followed` that is not `null`; this is where to look.

Environment (or the same key in `.work/parity.env`; the environment wins):

- `PARITY_NEW_ROOT`: NEW's checkout, absolute or relative to this repo's root; default this tree.
  NEW's servers and its queue worker run from it (write mode: from a per-side copy of it, see
  "Per-side storage"), and `--new-binary` defaults to `<PARITY_NEW_ROOT>/target/release/einundzwanzig-portal-rust`.
  For a build in another worktree, run the harness from the main tree:
  `PARITY_NEW_ROOT=<worktree> tools/parity/run.sh --write --scope meetup-events --new-binary <worktree>/target/release/einundzwanzig-portal-rust`.
  A path that is not a directory is an error (exit 2).
- `PARITY_KEEP_RUNS` (default 5): finished runs kept per mode in `.work/runs`. At harness start older
  runs are deleted and bulky files (`*.log`, `*.json`, `*.jsonl` over 64 KiB, never `report.json`) of the
  kept ones are gzipped. A run directory without `report.json` that is younger than 6 h is left alone
  (another harness may be writing it).

Exit codes: 0 pass, 1 differences or calibration failed (also: NEW's `migrate` failed in `--schema`),
2 harness error or gate failure (also: `parity_base` busy), 3 NEW side not implemented (no binary, or
the clone preflight failed on NEW).

- `--scope DOMAIN`: write modes only. Runs the scenarios of one domain of `write-inventory.json`
  (`meetup-events`, `meetups`, …). A domain without a scenario is an error (exit 2).

Run `--write-selftest` and `--write-mutation-probe` after every change to the write mode
(`lib/write*.py`, `lib/dbstate.py`, `lib/sinks.py`).

Run `--selftest` and `--mutation-probe` after every change to the harness, and `--schema-selftest`
and `--schema-mutation-probe` after every change to `lib/schema.py`. A diff engine that has not
shown it can report a planted difference proves nothing with `differences=0`.

### Run-scoped inputs

`harness.py` (`prepare_run_env`) prepares two inputs per run and hands them to both apps:

- `VEREIN_GATE_TOKEN`: a random `parity-gate-<hex>` token, set on OLD and NEW, so the corpus can
  send `/api/verein/gated-meetups` with the right, a wrong and no Bearer token. The netns has no
  egress, so OLD's call to the Verein API fails soft and an authorized request answers `[]`.
- Image fixtures: five generated pictures (`lib/images.py`, `write_fixtures`) written to
  `<OLD>/storage/app/parity-fixtures-<stamp>/` (gitignored there by `storage/app/.gitignore`).
  OLD's Glide reads them from `storage_path('app')`. NEW gets `IMAGE_SOURCE_ROOT=<OLD>/storage/app`
  and must read `/img` sources relative to it (contract for NEW). The fixture folder and OLD's
  Glide cache for it (`storage/app/private/.cache/parity-fixtures-<stamp>/`) are removed at the
  end of the run; folders older than 24 hours from a killed run are removed at the next start.

### NEW's settings come from OLD, never from NEW's own `.env`

NEW starts with cwd = repo root, so the framework also reads NEW's untracked local `.env`. A result
must not depend on that file. Every setting a parity result depends on is therefore set in NEW's
process env, and a process variable wins over `.env` (laravel-rust-core 0.1.3,
`src/config/env.rs`, `Env::from_process`: "A variable already set in the process takes precedence
over `.env`.").

`lib/config.py`, `NEW_MIRRORED_KEYS`, lists the OLD settings that NEW is started with
(`mirrored_for_new`, applied in `lib/servers.py`, `new_env`):

- `SESSION_LIFETIME`: session and XSRF cookie Max-Age. OLD's production `.env` sets 999999 minutes;
  NEW's framework default is 120. Without the mirror, a run with NEW's `.env` moved aside reported
  82 differences, all of them cookie `max-age` (measured 2026-12-02).

Each key is read from OLD's `.env` at run time. If that file does not set the key, the default in
OLD's own config file is used (`config/session.php`: `env('SESSION_LIFETIME', 120)`), because that
is what OLD runs on. If neither is found, the run stops with a harness error naming the key. The
value is never printed or written; `report.json` lists the key names under
`env_keys_mirrored_to_new`. No other key of OLD's `.env` is copied to NEW this way. To add a
setting, add a key to `NEW_MIRRORED_KEYS` with its OLD config file and default pattern; a unit test
checks the pattern against the real OLD checkout.

### Verdict: floor, unsent routes, throttle

The floor is the set of covered public GET routes (or, with `--only`, the selected ones). A
corpus run passes only if every one of them was actually exchanged (`unsent_routes=0`) and
`requests >= floor`. Every 429 on either side counts in `throttled` (per side in the report as
`throttled_by_side`) and fails the run, because no corpus request is meant to meet a limiter.
That is enforced, not hoped for: the client sends at most 25 requests per source address
(`lib/client.py`, `REQUESTS_PER_IP`, spread over 127.0.0.x), and the inventory gate fails when a
covered route's limit is not above that budget (`ThrottleRequests:N`, named limiters `calendar`
60 and `livewire` 120, unnamed default 60; `throttle_min_limit` in the summary). `/error/429` is
left out of the corpus for the same reason: its 429 would count as throttled.

### What OLD 593480a added to the corpus

`lib/corpus.py` follows OLD production (593480a, 2026-12-04): `/api/meetup-events` and
`/api/meetup-events/{date}` (the month path) with `ListMeetupEventsRequest`'s filters, valid
(`meetup_id` as scalar, CSV and array, `country` in either case, `from`/`to`, `upcoming`, combined, an
event with several links) and invalid (422: `limit`, bad ids, a three-letter country, a malformed date,
`to` before `from`, `upcoming` with `from` or as `true`, also without `Accept: application/json`); the course with the
most events (`from_iso`/`to_iso`); the covered `{country:code}` routes (legacy redirects, legacy stream
calendar) also with the code in upper case (resolves as in lower case), an unknown code (`zz`) and a language
code (`en`), both 404 since df01b49 except on the `settings` redirect, which binds no country;
`/de/settings/password`, whose page c867e15 removed (GET as HTML and JSON, and a PUT: the path now reaches the
fallback route); and the public files listed under `exclusions.json` below.

### Body modes

A corpus request carries `body`: `compare` (default) or `html-redesign`. With `html-redesign`
the body is not compared when OLD answers `text/html`; an info entry says so, status and headers
stay strict. HTML pages are a redesign (plan: HTML differences are not objected to) and are
compared by page-level checks, not here. Error pages, 404s of the image and flag routes and the
browser variants of the ICS and Verein requests use it; JSON variants stay fully compared.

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

One exception to "one side only is a difference" (`ics-now-crossing`): OLD's feed keeps an event
while `start >= now()` (a cancelled one while `start >= now() - 30 days`,
`MeetupEvent::scopeVisibleInCalendarFeed`). When that boundary lies between the start of the request
that has the event and the end of the request that lacks it, the event crossed `now` between the two
requests, and the run reports an info entry instead of a difference. Measured on 2026-12-02: a read
selftest straddled 17:00 UTC and lost meetup-event-4138 (18:00 Europe/Berlin) on the later side in
three calendar variants. The reverse direction (the later request has an event the earlier one lacked),
a boundary outside that span, and a floating DTSTART stay differences (`tests/test_diff.py`,
`IcsNowCrossing`).

### Image comparison

Raster images (`image/*`, not SVG) on both sides go through `lib/images.py`: detected format,
frame count, pixel size after EXIF orientation (exact), and a pixel tolerance on premultiplied
RGBA: mean absolute difference <= 3.0 (0..255) and at most 1 % of pixels off by more than 64.
Status, Content-Type and Cache-Control stay strict headers. Measured 2026-12-02 against OLD's
real Glide output: a correct re-implementation with another encoder and resampler stays at
MAD <= 1.28 and outliers <= 0.039 %; a wrong crop anchor, stretching or ignored EXIF rotation
lands at MAD >= 16.5 and outliers >= 10.8 % (numbers per fixture in the module docstring). The
corpus requests `/img` and `/img-public` with the only parameter set OLD generates
(`w=900&h=900&fit=crop&fm=webp`, `Meetup::logoSquare()`), for each fixture, a missing file, a
`..` path, two dump media paths and the logo fallback.

## The base database

`parity_base` is the quarantined dump and is never modified. The harness never opens a session on it:
`lib/db.py` refuses any statement against it, and the only thing that reads it is
`CREATE DATABASE … TEMPLATE parity_base`, sent over a connection to `postgres`. Postgres refuses that
statement while any other session is connected to the base. The harness then stops with exit 2 and
names the connected sessions by pid and `application_name` only (from `pg_stat_activity`), for example
`parity: result=ERROR parity_base is busy: … connected: pid=12647 application_name=psql. …`.
Its own psql sessions identify themselves as `application_name=parity-harness`.

## Schema diff (`--schema`)

The left side is a clone of `parity_base` without the harness fixtures (no `cache` tables). The right side
is an empty database (`template0`, the base's encoding and locale) on which the NEW binary runs
`migrate --force`. The binary runs in an empty directory, so only the migrations and schema file
compiled into it count, never a `database/schema` file or `.env` of the tree it was built from.
Its output goes to `new-migrate.log` in the run directory. If `migrate` fails, the run ends with
`result=FAIL reason=migrate-failed`, exit 1.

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
each with its reason:

- `applies: both`: excluded wherever it exists (`migrations`, the bookkeeping table of each framework).
- `applies: new-only`: a framework table NEW adds under its own name. Excluded only while OLD has no
  table of that name; a collision with an OLD table is reported as a difference. When NEW creates its
  framework tables under new names (plan P2: sessions, queue), add those names here as `new-only`.

An excluded table takes its columns, indexes, constraints and owned sequences along; the report lists
every exclusion with the sides it was present on and the number of objects it hid. An entry that
matched nothing is listed under `unexercised_exclusions` and does not fail the run. The calibration
modes apply no exclusion.

Summary line: `parity: mode=schema result=PASS|FAIL differences=N tables_left=… tables_right=…
excluded_tables=… excluded_objects=… unexercised_exclusions=… classes=<class>:<kind>[:<property>]=<n>,…`.
The run directory holds `report.json` (every difference with both values), `schema-left.json`,
`schema-right.json` (the full snapshots) and `new-migrate.log`.

`--schema-mutation-probe` picks its targets from the clone's own catalog and plants:
drop a column no index, constraint or view uses; change a varchar column to `text`; set a default;
drop NOT NULL (two differences: the column and its NOT NULL constraint); drop an index that backs no
constraint; flip an FK's ON DELETE action; change a sequence's increment; add a table. As a negative
control for the normalization it also renames one auto-generated NOT NULL constraint, which must not
be reported. It passes when the reported set equals the planted set exactly.

## Scenario `compat-sanctum`

Plan DoD P2: an OLD-minted Sanctum token authenticates on NEW. The harness mints tokens exactly as
OLD's `laravel/sanctum` v4.3.3 does (`HasApiTokens::createToken`, `generateTokenString`): plaintext =
40 random alphanumerics followed by their `crc32b`, stored `token` = sha256 hex of the plaintext,
bearer = `<id>|<plaintext>`, `tokenable_type` = `App\Models\User` (OLD has no morph map),
`abilities` = `["*"]`. OLD has no `config/sanctum.php`: no token prefix and no global expiration, but a
token's own `expires_at` is honored. The same rows (same ids, same hashes) go into both clones, after
the sentinel preflight. The plaintexts are never logged or written.

Every case calls `GET /api/user` (the one Sanctum route NEW implements today) on OLD and NEW from
the same source address and diffs the responses with the normal rules and `accepted.json`:

| Case | Authorization | OLD must answer |
|---|---|---|
| `valid` | `Bearer <id>\|<plain>` | 200, that user |
| `valid#plaintext-without-id` | `Bearer <plain>` | 200 (Sanctum looks the hash up without an id) |
| `valid#future-expiry` | token with `expires_at` tomorrow | 200 |
| `valid#other-user` | token of a second user | 200, the second user |
| `valid#lowercase-scheme` | `bearer <token>` | 200 |
| `valid#comma-suffix` | `Bearer <token>, parity` | 200 (OLD cuts at the first comma) |
| `valid#after-other-scheme` | `Basic …, Bearer <token>` | 200 (OLD takes the last `Bearer ` anywhere) |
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
| `wrong-secret#no-accept` | wrong secret, no Accept header | 302 to /login (owner-approved difference in `accepted.json`) |

Every case except `valid#no-accept` and `wrong-secret#no-accept` sends `Accept: application/json`.
Calibration: each case states the status OLD must return, and for a 200 the user id. A case where OLD
answers otherwise fails the run (`calibration_failures`), so a broken mint cannot pass as "both sides
said 401". After the requests the harness also compares, per token, whether `last_used_at` was stamped
(`db_differences`). Response bodies hold personal data, so stderr shows only where a body differs; the
values are in `report.json`.

Summary line: `parity: mode=compat-sanctum result=PASS|FAIL cases=N differences=N response_differences=…
db_differences=… calibration_failures=… accepted=… stale_accepted=… throttled=…`.

## Write parity (`--write`)

Plan DoD P5: every write path of NEW leaves the same response, the same database state and the
same side effects (`api_changes`, broadcasts, webhook deliveries) as OLD.

### Write inventory and its gate

`write-inventory.json` classifies every write operation of OLD, grouped by domain:

- `routes`: every route of OLD's `route:list` with a method other than GET/HEAD/OPTIONS. Each is
  in scope with an `operation`, or `"scope": "out"` with a `reason` (redirect-only routes, the
  Livewire transport, Horizon, broadcasting auth, MCP and OAuth, which P6 covers). Livewire's hashed
  prefix is normalized to `livewire-{hash}/`.
- `get_writes`: GET routes that write (LNURL and Nostr login callbacks, the mobile login flow).
- `livewire`: every public method of every Livewire component (single-file components under
  `resources/views/livewire/**` up to `?>`, class components under `app/Livewire/**`), with
  `kind` `write`, `read` or `ui`. Lifecycle hooks (`mount`, `render`, `boot*`, `hydrate*`, …),
  trait lifecycle hooks (`mountSeoTrait`) and computed getters (`get…Property`) are classified
  automatically; property hooks (`updated*`, `updating*`) are actions and need an entry.
- `traits`: every trait a component uses.

The gate (`lib/write_inventory.py`, runs at the start of every write mode) fails on an
unclassified write route or Livewire method, on a stale entry (route or method no longer in OLD),
a duplicate, an entry without domain or real reason, an unknown domain or kind, a scenario that
covers something that is no in-scope write operation, and below the floors (52 write routes,
146 Livewire actions). A new write route in OLD therefore stops every write run until it is
classified. The summary line gives the totals and stderr one line per domain
(`operations`, `http`, `livewire`, `with_scenarios`).

### Scenarios

`lib/write_scenarios.py` defines the scenarios. A scenario has an `id` (`<domain>:<name>`), the
inventory keys it `covers`, a list of `steps` (method, path, JSON body, the identity whose token
is sent, the status OLD must return, response keys that are random), the `tables` it may write,
and `expect` (rows inserted per table, tables that must stay untouched, the number of broadcasts
and webhooks; `min:N` for a lower bound). A path may refer to an earlier step of the same side:
`{step:store:data.id}`.

Identities and fixtures come from the base data (`plan_context`): a meetup with RSVP enabled and a
creator without roles (owner), a user without relation to it (stranger), a token user for the
revoke flow, an open and a closed event, a city, lecturer and course. The fixture adds three
Sanctum tokens (minted as in `compat-sanctum`, plaintext never logged) and a webhook subscription
for `meetup` and `meetup-event` pointing at the local webhook sink, with a known secret stored
Laravel-encrypted with OLD's `APP_KEY` (`lib/laravel_crypto.py`). The fixture SQL is literal text
(fixed timestamps), so every clone gets the same bytes.

Each scenario runs on three fresh clones of `parity_base`: `_w<i>r` (reference, never served),
`_w<i>a` (left) and `_w<i>b` (right). The fixture goes into all three and their table hashes must
match before anything is sent. Then the left app gets its steps and drains its queue
(`queue:work database --stop-when-empty`), then the right app does the same. Each side's time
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
  `sessions`, `cache`, `cache_locks`, `migrations`, `job_batches`; `jobs` and `failed_jobs` compare as
  (class, queue) lists after the drain.
- Broadcasts: OLD's `reverb` driver posts to `/apps/<app id>/events`; the harness points both sides
  at a local sink (`lib/sinks.py`, port 8021) with their own app id and compares name, channels and
  data in order.
  A lone string `channel` (pusher-php-server's form for one channel) compares as `channels: [channel]`
  (NEW's reverb driver always sends `channels`; Reverb reads both alike); both keys, or a non-string
  `channel`, compare raw.
- Webhooks: OLD's `DeliverWebhookJob` refuses anything but https to a public address, so the sink
  listens with TLS on `203.0.113.10:8443` (TEST-NET-3, added to the namespace's loopback; it never
  routes anywhere) with a throwaway CA generated per run that only the apps trust
  (`PHP_INI_SCAN_DIR`, `SSL_CERT_FILE`). The sink compares headers and body; the
  `X-Portal-Signature` is verified against the known secret and becomes `<valid>`/`<invalid>`.
  A side effect that arrives outside a side's window is a calibration failure.

Calibration: OLD must return each step's expected status, write only declared tables (plus
`api_changes`, `webhook_deliveries`, `webhook_subscriptions`, `personal_access_tokens`, `media`),
insert the expected rows, produce the expected broadcasts and webhooks with valid signatures, and
leave no job in the queue and none failed. A scenario that fails its calibration fails the run, so
"both sides wrote nothing" cannot pass.

NEW: before a scenario runs, every step's concrete path is matched against NEW's
`route:list --json`. A scenario NEW has no route for is `NOT-IMPLEMENTED` (exit 3 when no scenario
failed), never a crash and never a pass.

Summary line: `parity: mode=write|write-selftest result=PASS|FAIL|NOT-IMPLEMENTED scenarios=N passed=…
failed=… not_implemented=… differences=… response_differences=… db_differences=…
side_effect_differences=… calibration_failures=… elapsed_s=…`. stderr shows where a difference
is, never its value (bodies hold personal data); values are in `report.json`.

### NEW's own migrations on the write clones

`parity_base` holds OLD's schema. Before the fixture goes into the right clone of `--write`, the
harness runs NEW's `migrate --force` on it (`WriteRun.migrate_new_side`, log `w<i>-new-migrate.log`).
OLD's rows in `migrations` stop the schema dump from loading, so only NEW's own pending migrations
run; today that is `2026_12_02_120000_create_queue_tables` (`queue_jobs`, `queue_failed_jobs`,
`queue_job_batches`, `queue_job_batch_jobs`). A migrate that fails, or leaves one of the four tables
missing, fails the scenario (`new:migrate`). The left and reference clones stay as they are: the
queue tables are excluded from the comparison (`dbstate.EXCLUDED`), so the reference hash does not
change. The production dump carries the four tables too (`--schema` reported them as
`collides-with-old` on 2026-12-05), so `--schema` compares them like any other table and
`schema-exclusions.json` no longer lists them.
After the drain, NEW's queue compares like OLD's: pending and failed jobs as (job, queue[, exception
class]) lists, the job being the payload's `displayName` when NEW sets one, else its `job` type.
Any other table a side has and the reference lacks is reported (`db:schema`, `extra-tables`).

Status 2026-12-04: verified against a NEW build that has the webhook job (`src/changes/webhooks.rs`,
`src/console/webhooks.rs`; release `preview-p6`). In the full write run of 2026-12-04 (111 scenarios,
PASS) 17 scenarios get webhook deliveries from both sides into the sink (5 of them the Livewire meetup
and meetup-event scenarios), NEW's attributed to the right side's drain window and
compared one by one with OLD's (`list_differences("webhook", …)`: count, path, headers with the
signature checked against the fixture secret, body), e.g. `meetup-events:store` 1/1,
`meetup-events:rsvp` 4/4, `mcp-oauth:tool-create-meetup-event` 5/5. A NEW side that dispatched
nothing would fail there as a `webhook` `count` difference; calibration only checks OLD's count.

### Per-side storage

No write scenario writes into OLD's or NEW's own storage (NEW's `storage/app/public` holds the
prod media copy). `lib/storage_roots.py`:

- OLD sides get `LARAVEL_STORAGE_PATH=<run>/storage/w<i>a|b/storage` (Laravel's own override,
  `Application::storagePath`), with the directories the framework expects and OLD's Passport keys
  linked in. The last segment is `storage` as in a checkout: OLD cuts media paths at `storage/app/`
  (`Meetup::logoSquare`, in `/api/btc-map-communities`), and without it each side's absolute path
  landed in the URL. PHP's built-in server keeps the process environment out of `$_ENV`/`$_SERVER`
  (variables_order `GPCS`), so a run-local `auto_prepend_file` copies that one variable over;
  measured 2026-12-02, an upload landed in OLD's tree without it.
- The NEW side runs from `<run>/new-base/w<i>b`: symlinks to every entry of `PARITY_NEW_ROOT`
  except `storage`, which is a fresh tree; `APP_BASE_PATH` points there (laravel-rust resolves every
  disk root against it).
- Guard: the top-level entries of both real public disks are listed before each scenario and
  compared after it; a change ends the run (exit 2) and names the tree.

### Uploads

A step may carry `files: {field: fixture}`; it goes as `multipart/form-data` (fixed boundary) with
the step's JSON body as form fields. Fixtures (`write.upload_fixtures`): `logo.png` 800x600 and
`avatar.jpg` 640x640, drawn by the image comparison's scene, identical in every run. Scenarios:
`meetups:logo` (`POST api/meetup/{meetup}/logo`, also 403 and 422), `courses:logo` and
`lecturers:avatar` (store, upload, 403). Compared beyond response and DB:

- `media` rows like every other table; OLD stores PHP's upload temp name (`php` + random
  characters) as `file_name`, normalized when new (`db-random-columns`); in an upload step's response
  the same name in storage URLs becomes `<upload>`.
- Files of each side's public disk (`write.file_differences`): the same paths (media ids
  translated through the id map, temp names normalized); originals byte-equal (sha256);
  `conversions/` and `responsive-images/` within the read mode's image tolerance (`lib/images.py`).
- Calibration `expect.files`: the number of files OLD wrote (`min:2` = original plus at least one
  conversion).

### Leaders

Fixture users `owner`, `stranger`, `candidate`, `board` and `service_owner` get a test Nostr identity:
`users.nostr = npub(secret_from_label(<name>))` (`lib/secp256k1.py`, `write_scenarios.test_npub`).
`meetups:leaders` appoints the candidate by npub (201, twice), checks 403 for a stranger, 422 for a
malformed npub, 403 for demoting the creator, and demotes the candidate. `meetups:leaders-new-account`
appoints an npub without an account: OLD creates the user with a random 10-character name; that name
is normalized for inserted `users` rows only (`db-random-on-insert`), and `name`/`avatar` of that
response are random keys.

### Semantic steps: logins and Livewire

OLD's Livewire actions and NEW's Inertia forms share no request format, so these steps compare the
outcome (`lib/semantic.py`, `lib/session.py`). Each yields a synthetic response on both sides:
status 200 (done), 422 (validation errors), 401 (login refused) or the HTTP error status, and a JSON
body with `ok`, `redirect`, `redirect_segments` and the sorted error keys. DB state, side effects and
queue lists compare as for every scenario.

- `login` (`flow` `nostr` or `lnurl`, `as` a key label): a cookie-jar session logs in with the test
  key of the label. OLD Nostr: GET `/login`, read `nostrChallenge` from the `auth.login` snapshot,
  sign a kind 22242 event with that `challenge` tag (BIP340), dispatch `nostrLoggedIn` through
  Livewire's update endpoint, follow the redirect. OLD LNURL: `k1` from the snapshot, the "wallet"
  (another source address) calls `GET /api/lnurl-auth-callback` with a DER signature over the k1
  bytes and the compressed key, the browser calls `/auth/complete-lightning/{k1}`. Compared: status
  of the login page, callback and completion, the redirect path, whether the session ended logged
  in, and the page after the redirect. Not compared: the submit status (Livewire 200 vs. Inertia 302).
- `livewire` (`as`, `page`, `component`, `updates`, `calls`): GET the page in that user's session
  (logged in by Nostr first if needed), POST the component's snapshot with the property updates and
  calls. A string parameter may reference an earlier step (`{step:store-a:data.id}`). As in a browser,
  later steps on the same page and component post the snapshot the previous update returned (property
  updates carry over); the page is loaded again after a redirect, an error status, or `"reload": true`.
  A scenario with `"old_error_prefix"` (e.g. `"form."` for a Livewire Form object) has that exact prefix
  stripped from OLD's error keys before they are compared; undeclared scenarios compare the keys as they are.
  A login that only opens the session for a Livewire step does not load the page after the redirect
  (OLD's dashboard renders in 30 to 40 s on the dump, measured 2026-12-02); explicit `login` steps do.
- `visit` (`as`, `path`, `referer`): a plain GET in that user's session (logged in by Nostr first), the same
  request on both sides, so it needs no NEW mapping. Compared: the status and the redirect path. For GET routes
  that write for a signed-in user: `navigation:lang-country-switch` switches the owner to `pl-PL`
  (`users.lang_country`) and tries a value outside lang-country's allowed list, which only redirects back.
- `sql`: a statement the harness runs on the side's clone, the same text on both sides. Uses:
  `admin:webhooks` gives the logged-in `board` user the first board npub of OLD's
  `config/einundzwanzig.php`, because BoardGate compares `users.nostr` with that list and no test key
  can sign for a real board member; `settings:livewire-delete-user` gives the candidate a password NEW's
  form still asks for; `meetups:retired-slug` puts the `meetup_slug_redirects` row a slug rename leaves
  behind, so NEW is compared on the redirect without the rename form (which `meetups:livewire-edit-slug`
  drives on OLD).

- `browser` (`as`, `method`, `path`, `form`, `guest`, `handoff`): the same plain (or form-encoded) request on both sides in that user's
  session, for routes a page's script calls (the mobile confirm, the signer callbacks). It needs a route on
  NEW (the write gate checks it like a JSON step). `handoff: true` reads the app's deep link from the answer
  and compares only its shape and whose token it is (`token_user`: the token's `/api/user` id), never the token.

Extras of a `livewire` step (`lib/semantic.py` docstring, unit tests in `tests/test_flow_steps.py`):

- `nostr_event` (`as`, `content`, `tamper`, optional `challenge`): `{nostr-event}` in the call parameters (or
  a JSON body, or a path) becomes a kind 22242 event signed at send time over the snapshot's
  `nostrChallenge` (NEW: the mapping's `challenge` path into the page). Events are never in the plan, so a
  long run cannot make them stale.
- `wallet` (a key label): the LNURL wallet answers the k1 of the snapshot's `lnurl` (NEW: `wallet_from`);
  the callback status is compared as `wallet`.
- `follow_dispatch` (a browser event name): OLD dispatched an event whose `url` the page's script opens; the
  harness visits it and compares the answer as `followed` (NEW: the mapping's `follow` path into a JSON
  poll answer). With `handoff: true` the followed page is read for the mobile deep link as above.
- `old_html_errors` (`{key: text}`): Livewire keeps only errors named like a component property in the
  snapshot (`SupportValidation::dehydrate`); an error under another key (`nostr` in link-identity) is only
  rendered, so the step names the text that shows it. Separately, an error bag the request carried in and a
  call that then redirects left unchanged is stale (Livewire keeps the bag until a `validate()`), so it is
  dropped; without a redirect the carried bag still counts, as the page still shows it.
- `component_data`: picks one of several instances of a component on the page by snapshot data (the profile
  page's `timezone.chooser` with `withRedirect` false, not the sidebar's).

A scenario's `expect.failed_jobs` (`[[job, queue, exception], ...]`) is the exact list of jobs OLD must
fail; any other failed OLD job is a calibration failure. Only `settings:livewire-delete-user` uses it (see
its comment and accepted entry).

The test keys are checked against OLD's own libraries (2026-12-02): `eza\lnurl\auth()` accepts the
ECDSA signature and rejects one over another digest, swentel nostr-php `Event::verify()` accepts the
event and rejects it with changed content, `Key::convertPublicKeyToBech32()` gives the same npub
(`tests/test_write_followups.py`, `TestKeys`).

Scenarios: `auth:nostr-login` (existing user; tampered event refused), `auth:nostr-login-new-account`,
`auth:lnurl-login` (new account; the login key is stored and burned), `services:livewire-create`
(missing name: 422; no URL: OLD writes nothing but answers 200 without an error key, because
`ServiceForm::validateAtLeastOneUrl()` throws a ValidationException from an empty validator; then
created, and once more with a 300-character URL), `services:livewire-edit-delete` (403 for a stranger, edit
and delete by the creator), `meetups:dashboard-my-meetups`, `settings:api-tokens`, `tags:picker-create`
(too short, created, duplicate in another case), `admin:webhooks` (403 without board, approve, reject,
revoke two subscriptions created through the API), `navigation:lang-country-switch` (`visit` steps),
`cities:meetup-form-choose-city` (the meetup forms' OpenStreetMap search and pick: too short, created, a hit
index the search did not return, the same place again selects it, a name the country already has waits for
`confirmDuplicateCity`), `meetups:retired-slug` (a retired slug: 301 with the query kept, the event page
answers 200 under any slug, the API resolves it directly; then a redirect is planted on the first meetup
`/api/btc-map-communities` lists in production, and the list is read: 362f5dd keys a community by
`stableSlug()`, its oldest slug), `course-events:livewire-add-city` (053bd0c: the course date form's
OpenStreetMap search; too short, the stub's street row filtered out so index 1 is no hit, `useCity` creates the
city with its OSM reference, the same name in lower case selects it again). `cities:livewire-create` sends the place-picker
pick (`osmPlace`) the city forms take their coordinates from since OLD 593480a: typed coordinates without a
pick and a pick at 0/0 are refused; `cities:livewire-edit` step `enrich-osm` moves a city by a pick.

OLD 593480a raised the URL fields of the meetup, meetup-event, course-event, lecturer and service forms from
`max:255` to `max:2048` (signal 510). `meetups:store-update`, `lecturers:store-update`,
`course-events:store-update`, `meetup-events:store`, `meetup-events:update` and `services:livewire-create`
send a 300-character URL (accepted) and, where the API takes it, a 2050-character one (422).

The meetup forms' city search calls Nominatim. Write runs start a stub on 127.0.0.1:8022 inside the netns
(`lib/sinks.py`, `NominatimStub`) and point both sides at it with `NOMINATIM_URL`; it answers every `/search`
with a settlement named like the query (its `osm_id` is derived from the name, so the same query is the
same place) and a street the forms filter out.

Flow scenarios (`lib/flow_scenarios.py`, 2026-12-04): `auth:login-lightning` (poll before and after the
wallet answered, `resetAuth`), `auth:login-request-challenge`, `auth:mobile-lightning` (mobile page, wallet,
deep link with a token of the new account), `auth:mobile-signed-in` (confirm twice, `switchAccount`, confirm
signed out), `auth:mobile-nostr-challenge`, `auth:mobile-token`, `auth:mobile-signer-callbacks`,
`auth:check-auth-error`, `auth:logout` (web logout and the verify-email page's button),
`settings:livewire-profile-page` (name, timezone, privacy hint; the removed password page for a fresh client
and for the signed-in owner, and its PUT), `settings:livewire-delete-user` (OLD 593480a: the confirmation word,
wrong then trimmed lower-case; the candidate first gets one row in each table its deletion purges,
`User::booted` and spatie's traits: a Sanctum token, Passport access, refresh, auth and device codes, a login
key, a badge, a role and a permission, and all nine must be gone),
`settings:livewire-link-identity` (wrong intent, missing acknowledgement, key added),
`settings:livewire-link-identity-merge` (the candidate merged into a new Lightning account),
`webhooks:livewire-settings`, `tags:livewire-moderation` (approve, reject, edit, feature, reorder, move; fc1e2db:
saves with `editLocale` `cs` and a crafted `xx`, which OLD resets to the request's locale),
`meetups:livewire-create`, `meetups:livewire-edit` (form and leaders), `meetups:livewire-edit-slug`
(reserved and taken slug refused, a typed slug slugified, BTC Map read after the edit, the old slug redirects
and resolves on the API, taking it back retires the other one), `meetup-events:livewire-save`,
`meetup-events:livewire-cancel-delete`, `meetup-events:livewire-landingpage-delete`.

### MCP and OAuth (`mcp-oauth`)

`lib/mcp_scenarios.py` holds the domain: the JSON-RPC protocol (initialize, notifications, ping, the
lists, unknown methods and tools, 401, GET/DELETE 405; `protocol-headers`: OLD 593480a's laravel/mcp
refuses a foreign `Origin` with 403 and checks the `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name`
headers against the body, 400 on a mismatch; a JSON-RPC error now carries an HTTP status too: method not
found 404, internal error 500, any other 400, so an unknown tool, `"arguments": null` and a super-admin tool
called by a non-admin answer 400), at least six `tools/call` steps per tool of
`src/mcp/tools.json` (owner, stranger, missing and wrong arguments, unauthenticated; the super-admin
tools also as a non-admin, and the forbidden fields `password` and `remember_token`), and the OAuth
server (registration, authorization code with PKCE, consent and deny, the error paths, token errors,
the device grant, the transient `laravel_token` cookie, and tokens OLD issued used on the other side).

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
  tokens (OLD: the Blade form's `_token`/`auth_token`; NEW: the Inertia props `csrfToken`/`authToken`),
  post the answer (`_method=DELETE` for deny). With `exchange`: the code goes to `/oauth/token`, the
  access token calls `/mcp`, the refresh token is redeemed, the new token calls `/mcp`, the old one
  must be refused, and the used refresh token is replayed (refused). Compared: statuses, what the
  consent page shows (client name, scope descriptions, a 16-hex SHA-256 prefix of the signed-in email
  and whether it reads as an address rather than ciphertext; the address itself never lands in a
  report), the redirect with the code masked (`<code>`), token responses with tokens masked
  (`<token>`) and `expires_in` in whole minutes, and the MCP results.
- `oauth-old-token` (`mcp`): needs the scenario key `old_issued_token` (`as`, `redirect_uri`). Before the
  clones are compared, OLD runs on a fourth clone of its own, registers a client and issues an access
  and refresh token for the label; that client's `oauth_*` rows are copied into the reference and
  both side clones and the fourth clone is dropped. The step then sends `mcp` with OLD's access
  token, redeems OLD's refresh token, sends `mcp` with the new and with the old access token, and
  replays the refresh token. The tokens are held in memory only, never reported.
- `transient` (`as`, `mcp` the JSON-RPC request): POST `/oauth/token/refresh` in the user's session, then `/mcp` with the
  `laravel_token` cookie: with the session's XSRF token, without a CSRF header, and with a wrong one.

DB state: the 80-hex ids of `oauth_auth_codes`, `oauth_access_tokens`, `oauth_refresh_tokens` and
`oauth_device_codes` and the uuid of `oauth_clients` are random; such rows pair by content, not by
key, and differing keys are no `id-allocation` (`db-oauth-random`). `access_token_id` of a refresh
token and a device `user_code` are random columns. Expiry columns become `<now+Ns>` when they are
the side's window plus the Passport lifetime (access 8 h, refresh 14 d, codes 600 s).

Both apps need the same Passport key pair: the storage roots link OLD's `storage/oauth-private.key`
and `oauth-public.key` read-only into OLD's and NEW's per-side storage; the keys are never read by
the harness and never printed. An OLD checkout with neither key file (a fresh clone, the keys are not
versioned) gets a throwaway RSA pair generated once per run under `.work/runs/<stamp>/passport-keys/`
instead (`lib/storage_roots.py`, `passport_key_source`/`passport_key_dir`; the run log says which). Without
it every request that reaches the passport guard ended in a 500 ("Invalid key supplied"), not in OLD's
answer. A half pair or a dangling key link stops the run (HarnessError naming the file): that is a broken
checkout, and a generated pair would hide it. The well-known metadata documents are read-mode corpus entries
(`lib/corpus.py`).

### NEW mapping (`write-new-mapping.json`)

The NEW side of semantic steps. `null` (or a missing step) means NEW has not implemented it: the
scenario is `NOT-IMPLEMENTED`, never skipped. The write gate fails when a scenario with Livewire steps
has no key (write `null`), when a key names no such scenario, when a non-null entry lacks one of the
scenario's Livewire steps, or when `login` lacks `nostr` or `lnurl`.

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
  step's `page` path (query ignored) counts as no redirect: it is Inertia's form that stays on its page,
  which Livewire re-renders in place; a redirect anywhere else still compares.
- Extras: `body_from` (a dotted path into the page whose object the form starts from, as `useForm(props)`
  does; `body` overrides fields), `challenge` (where a `nostr_event` reads its challenge), `error_keys`
  (`{NEW key: OLD key}` where the Livewire property has another name than the form field), method `GET` (an
  Inertia visit without a body whose page later steps without `page` use), `follow` and `wallet_from` (see
  the step extras above), `keep_redirect: true` (a redirect to the page's own path with another query is a
  real redirect, e.g. the mobile switch-account back to `/auth/mobile?...`). An Inertia 409 with
  `X-Inertia-Location` counts as the redirect it hands the browser. `writes` is a note for the reader.

The paths above are examples; the shipped file has every entry `null`. The login handler in NEW's
source (`src/http/handlers/auth/login.rs`, untracked on 2026-12-02) matches the `login` example, but no
binary with it was available to verify it.

### Not covered yet, and why

Every in-scope write operation has a scenario (`--write-inventory` on 2026-12-04:
`in_scope_write_operations=107 operations_with_scenarios=107`); the 16 out-of-scope entries carry their
reason in `write-inventory.json`. What the scenarios still do not reach:

- LNURL login of an existing user (needs a CipherSweet blind index of a test key in the fixture); the
  scenarios log in by LNURL only as a new account, existing users by Nostr.
- E-mail flows: NEW ships without mail transport (console decision 2026-12-03), so the verification
  e-mail and `settings.profile::resendVerificationNotification` are out of scope.
- `meetups.landingpage::deleteEvent` by a non-leader and with an event of another meetup: OLD's
  `deleteEvent` asks only `$this->meetup->leadByMe` (a non-leader's call is a silent no-op with 200)
  and never matches the event against the page's meetup, so a leader of one meetup can delete any
  meetup's event through its own landing page. NEW's `meetup_event_forms::destroy` refuses both
  (`authorize`, `belonging_to`; read in the source, not run). Pinning either would compare a hole in OLD, so
  `meetup-events:livewire-landingpage-delete` deletes the leader's own event only.
- The 13 Nostr console and scheduler commits of OLD 3a32c2e..593480a (a5d85fa d24dfa2 f2e1d39 7900f9e 76581ea
  5cee9dd bd4b6fe fae4eff 77acfd0 005038d 8d75780 5b441d7 fca28d2) have no HTTP surface: the P7b-2 Rust tests
  cover them (plan `test-strategy.md:213`, row "`Console/` (162), `Jobs/` (20), `Notifications/` | port").
- `tags:livewire-moderation` runs only when OLD's `config/einundzwanzig.php` names a tag editor npub
  (`TAG_EDITOR_NPUB`); without one the scenario is not planned and `operations_with_scenarios` drops by
  its seven tag actions.

All accepted write entries are decided (`approved_by: console`, 2026-12-04). The two NEW defects the
P7 run found are fixed and pinned instead of accepted: `event: {}` on the Nostr token exchange
(`auth:mobile-nostr-challenge`, steps `invalid` and `empty-event`) and the RFC 3986 `%20` in the
switch-account redirect (`auth:mobile-signed-in`, step `switch`).

The session driver sends NEW's current Inertia asset version: with built assets
(`public/build/manifest.json`, `npm run build:ssr`) the version is the manifest hash and a GET visit
without it answers 409, so a first visit without a known page is retried once with the version the 409
names, as a browser that loaded the HTML document would send it.

## Unit tests

```sh
python3 -m unittest discover -s tools/parity/tests
```

They need no database and no apps. They cover the diff rules, each normalizer (the
dropped shape and the shape that still diffs), the mutation planter, the inventory gate,
`accepted.json` matching, the `--only` filter and the verdict, the schema diff with its
normalization, exclusions and mutation planner, the Sanctum token minting, case list and
calibration, the base-database guard and the busy-base message, the event-level ICS diff,
the image diff and fixtures (`test_ics.py`, `test_images.py`), the `html-redesign` body mode,
the throttle budget check, the P4 corpus coverage (`test_corpus.py`), and the write mode:
the write-inventory gate and extractor plus the shipped inventory against OLD's Livewire source
(`test_write_inventory.py`), the DB-state diff with pairing, id maps and normalizers
(`test_dbstate.py`), NEW route matching, step references, side-effect views, signature check,
calibration and probe verdict (`test_write.py`), and the Laravel encrypter against PHP reference
values, the session payload edit and both sinks (`test_laravel_crypto.py`). The write follow-ups:
NEW migrate step, NEW queue summary, `PARITY_NEW_ROOT`, per-side storage and its guard, multipart,
upload temp names, file comparison, random-on-insert names and the test keys with PHP-verified
vectors (`test_write_followups.py`), the session driver, Livewire and Inertia page parsing, semantic
outcomes and the NEW mapping gate (`test_semantic.py`), and run rotation (`test_rotation.py`).
The MCP/OAuth scope: references into tool results, typed body references, bearer and step headers,
MCP text expansion, random headers, the masked OAuth outcomes, the random-key pairing and expiry
normalization of the `oauth_*` tables, and the six-calls-per-tool coverage (`test_mcp_oauth.py`).

## Reports and data

All run data stays in `tools/parity/.work/` (mode 700, gitignored; `run.sh` refuses to run
if it is not ignored). Each run writes `.work/runs/<UTC stamp>-<mode>/`:

- `report.json`: differences, accepted, info, stale and unexercised accepted entries,
  inventory summary, egress facts, the normalizations in force with their reasons, the
  names (never values) of OLD `.env` keys that reach the app
- `captures.jsonl`: every request pair with status, headers and base64 body
- `corpus.json`, `old-routes.json`, and one log file per app (`old-a.log`, `old-b.log`, `new.log`)

The last stdout line is the summary (`parity: mode=… result=…`). The first 25 differences
also go to stderr.

## Files you edit

- `accepted.json`: approved differences. Each entry has `route` (glob over the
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
  `approved_by` (who decided; `console (proposed by test-engineer, pending)` would mark a proposal that applies
  in the run but still waits for the console). Accepted differences move to the scenario's `accepted` list in `report.json`; an entry whose scenario ran
  without a hit is stale and fails the run, one naming an unknown scenario stops it before the first scenario.
- `schema-exclusions.json`: tables `--schema` leaves out, each with a reason (see Schema diff).
- `exclusions.json`: in-scope OLD routes not in the corpus, each with a reason. The scope is every
  GET route of OLD plus the non-GET API, MCP and OAuth routes. An entry names one `route` or a
  `routes` list that shares one reason (HTML pages: "redesign, compared page by page"). The gate
  fails on routes that are uncovered and not excluded, on stale exclusions, on routes that are
  both covered and excluded, below the floors (61 API routes, 148 GET routes), and on a covered
  route whose rate limit the corpus could trip. `vendor/blade-flags/{flag}`, `robots.txt`,
  `img/einundzwanzig.png` (the file wins over the `img/{path}` Glide route) and `bitfest/{path}` (the
  static Bitfest build, sampled per file type from OLD's `public/bitfest`, plus a missing file) are files
  OLD's web server serves without a route (`lib/inventory.py`, `STATIC_ROUTES`).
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
- TCP connects to the resolv.conf nameservers and to 192.0.2.1 fail
- PHP cannot resolve `example.org` and cannot open 192.0.2.1:443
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
