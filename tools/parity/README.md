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

- Tools on `PATH`: `php`, `psql`, `socat`, `unshare`, `python3` (3.10 or newer), `ip`, `git`.
  `run.sh` checks for them and exits 2 if one is missing.
- Unprivileged user namespaces enabled (`unshare --user --map-root-user` must work).
- The parity Postgres (docker container `parity-postgres`, listening on 127.0.0.1:5433)
  holding `parity_base`, the restored and sanitized dump (plan P1, gate G0). Each run
  creates two databases from it with `CREATE DATABASE … TEMPLATE` and drops them at the end.
- The OLD checkout at `../einundzwanzig-portal` (set by `PARITY_OLD_ROOT`). Its `.env` must hold
  `APP_KEY` and `CIPHERSWEET_KEY`. The harness reads those two values at run time and
  never prints or writes them.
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
| `tools/parity/run.sh --mutation-probe` | like `--selftest`, but the right side sits behind a proxy that plants 4 differences (location, decimal, drop, field) | exactly those 4 are reported: `planted=4 … matched=4 missed=0 unexpected=0` |
| `tools/parity/run.sh --inventory` | route-inventory gate only: OLD `route:list` against corpus + `exclusions.json` | `result=PASS` |
| `tools/parity/run.sh --read` (default) | OLD (port 8001) against NEW (port 8002) | `differences=0`, one request per public GET route at least, no stale accepted entry, no 429 |
| `tools/parity/run.sh --schema` | schema of a bare `parity_base` clone against an empty database NEW migrated (`migrate --force`) | `result=PASS differences=0` (after `schema-exclusions.json`) |
| `tools/parity/run.sh --schema-selftest` | bare `parity_base` clone against a second one | `result=PASS differences=0` |
| `tools/parity/run.sh --schema-mutation-probe` | bare clone against a clone with planted schema mutations (see below) | every planted difference reported and nothing else: `missed=0 unexpected=0` |
| `tools/parity/run.sh --scenario compat-sanctum` | tokens minted the way OLD mints them, sent to OLD and NEW (see below) | `differences=0 calibration_failures=0`, no stale accepted entry, no 429 |

Options:

- `--only GLOBS`: comma-separated globs over the route URI, for example
  `--only api/meetups,api/cities` or `--only 'api/meetup*'`. Only the selected corpus requests
  are sent and diffed. The inventory gate still runs on the full corpus and logs its totals,
  and the summary line adds `only=… selected_routes=… selected_public_get_routes=…`.
  A glob that selects no corpus request is an error (exit 2), so a typo cannot pass by
  comparing nothing. With `--mutation-probe` the filter may leave fewer than 4 plantable
  responses, and the probe then fails.
- `--new-binary PATH`: the NEW binary for `--read`, `--schema` and `--scenario`. A relative path is resolved against the directory
  you call `run.sh` from. A missing or non-executable binary ends in `result=NOT-IMPLEMENTED`, exit 3.
- `--keep`: keep the clone databases (`parity_run_<stamp>_a|_b`, `_n` for the database NEW migrates in `--schema`) for inspection. Every run
  starts by dropping clones whose name stamp is more than 24 hours old (left behind by a killed run),
  so a kept clone survives at least that long and a concurrently running harness is never touched.
- `--workers N`: parallel exchanges (default 4).

Exit codes: 0 pass, 1 differences or calibration failed (also: NEW's `migrate` failed in `--schema`),
2 harness error or gate failure (also: `parity_base` busy), 3 NEW side not implemented (no binary, or
the clone preflight failed on NEW).

Run `--selftest` and `--mutation-probe` after every change to the harness, and `--schema-selftest`
and `--schema-mutation-probe` after every change to `lib/schema.py`. A diff engine that has not
shown it can report a planted difference proves nothing with `differences=0`.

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

## Unit tests

```sh
python3 -m unittest discover -s tools/parity/tests
```

They need no database and no apps. They cover the diff rules, each normalizer (the
dropped shape and the shape that still diffs), the mutation planter, the inventory gate,
`accepted.json` matching, the `--only` filter and the verdict, the schema diff with its
normalization, exclusions and mutation planner, the Sanctum token minting, case list and
calibration, the base-database guard and the busy-base message.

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

- `accepted.json`: owner-approved differences. Each entry has `route` (glob over the
  route-list key, e.g. `GET|HEAD api/user`), `where` (`status`, `header:<name>` or `body`),
  `path` (JSONPath, `[*]` = any index), `reason`, and `approved` (YYYY-MM-DD). Two optional
  fields narrow an entry: `when` (request headers, glob or `null` for absent) and `left`/`right`
  (exact reported values). An entry is *exercised* when the run's corpus holds a request it
  applies to. An exercised entry with 0 hits is stale and fails `--read`. An entry the corpus
  never reaches is listed as unexercised and does not fail the run. `--selftest` and
  `--mutation-probe` apply no accepted entry.
- `schema-exclusions.json`: tables `--schema` leaves out, each with a reason (see Schema diff).
- `exclusions.json`: in-scope OLD routes not in the corpus yet, each with a reason. The gate
  fails on routes that are uncovered and not excluded, on stale exclusions, and on routes that are
  both covered and excluded.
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
