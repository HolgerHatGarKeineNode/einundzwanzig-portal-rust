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
- For `--read` only: a NEW release binary. The default path is `target/release/einundzwanzig-portal-rust`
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

Options:

- `--only GLOBS`: comma-separated globs over the route URI, for example
  `--only api/meetups,api/cities` or `--only 'api/meetup*'`. Only the selected corpus requests
  are sent and diffed. The inventory gate still runs on the full corpus and logs its totals,
  and the summary line adds `only=… selected_routes=… selected_public_get_routes=…`.
  A glob that selects no corpus request is an error (exit 2), so a typo cannot pass by
  comparing nothing. With `--mutation-probe` the filter may leave fewer than 4 plantable
  responses, and the probe then fails.
- `--new-binary PATH`: the NEW binary for `--read`. A relative path is resolved against the directory
  you call `run.sh` from. A missing or non-executable binary ends in `result=NOT-IMPLEMENTED`, exit 3.
- `--keep`: keep the two clone databases (`parity_run_<stamp>_a|_b`) for inspection. Every run
  starts by dropping clones whose name stamp is more than 24 hours old (left behind by a killed run),
  so a kept clone survives at least that long and a concurrently running harness is never touched.
- `--workers N`: parallel exchanges (default 4).

Exit codes: 0 pass, 1 differences or calibration failed, 2 harness error or gate failure,
3 NEW side not implemented (no binary, or the clone preflight failed on NEW).

Run `--selftest` and `--mutation-probe` after every change to the harness. A diff engine
that has not shown it can report a planted difference proves nothing with `differences=0`.

## Unit tests

```sh
python3 -m unittest discover -s tools/parity/tests
```

They need no database and no apps. They cover the diff rules, each normalizer (the
dropped shape and the shape that still diffs), the mutation planter, the inventory gate,
`accepted.json` matching, the `--only` filter and the verdict.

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
