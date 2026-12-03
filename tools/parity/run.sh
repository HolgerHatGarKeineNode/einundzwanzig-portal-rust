#!/usr/bin/env bash
# Parity harness: compares OLD (PHP portal) against NEW (Laravel for Rust) on clones
# of the sanitized production dump. Strategy: docs/plans/.../test-strategy.md section 1.
#
# Modes (exactly one):
#   --selftest        OLD vs OLD on two clones; passes with differences=0
#   --mutation-probe  as --selftest, right side behind a proxy that plants 7 diffs
#                     (JSON, redirect, ICS, image); passes when exactly those 7 are reported
#   --inventory       route-inventory gate only (OLD route:list vs corpus + exclusions.json)
#   --read            OLD (8001) vs NEW (8002); default
#   --schema          schema of a bare parity_base clone vs an empty DB NEW migrated
#   --schema-selftest base clone vs base clone; passes with differences=0
#   --schema-mutation-probe  base clone vs a clone with planted schema mutations;
#                     passes when exactly those are reported
#   --scenario compat-sanctum  OLD-minted Sanctum tokens against OLD and NEW
#   --write-inventory write-inventory gate only (OLD write routes + Livewire actions)
#   --write           write scenarios, OLD vs NEW: response, DB state, broadcasts, webhooks
#   --write-selftest  write scenarios, OLD vs OLD; passes with differences=0
#   --write-mutation-probe  meetup-events:store with 7 planted diffs and a negative control
# Options: --only GLOBS (route-URI globs, e.g. api/meetups,api/cities), --new-binary PATH,
#          --keep (keep clone databases), --workers N (default 4),
#          --scope DOMAIN (write modes: one domain of write-inventory.json). Details: README.md.
#
# Exit codes: 0 pass, 1 differences / calibration failed, 2 harness error or gate
# failure, 3 NEW side not implemented.
#
# Isolation: everything runs in a fresh user+network+mount+pid namespace whose only
# interface is loopback; systemd-resolved's socket is masked there, so neither IP
# connections nor name lookups leave the machine. The apps reach Postgres through a
# unix-socket bridge (this script, host side) -> 127.0.0.1:${DB_PORT} inside.
#
# Data never leaves tools/parity/.work/ (gitignored): env copy, corpus, captures, logs.
set -euo pipefail

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
WORK="$HERE/.work"

for tool in php psql socat unshare python3 ip git; do
  command -v "$tool" >/dev/null || { echo "parity: result=ERROR missing tool: $tool"; exit 2; }
done
# Pillow decodes /img responses (lib/images.py) and writes the image fixtures; WebP support is required.
python3 -c 'from PIL import features; assert features.check("webp")' 2>/dev/null \
  || { echo "parity: result=ERROR missing python3 Pillow with WebP support (lib/images.py)"; exit 2; }

mkdir -p "$WORK/run" "$WORK/runs"
chmod 700 "$WORK"
if ! git -C "$HERE" check-ignore -q "$WORK/x"; then
  echo "parity: result=ERROR $WORK is not gitignored; refusing to write data there"
  exit 2
fi
if [ ! -f "$WORK/parity.env" ]; then
  install -m 600 "$HERE/parity.env.example" "$WORK/parity.env"
fi

conf() { grep -E "^$1=" "$WORK/parity.env" | tail -n1 | cut -d= -f2- | tr -d '"'; }
DB_HOST=$(conf DB_HOST)
DB_PORT=$(conf DB_PORT)

# One socket per run: a second run.sh must not replace (or, on exit, delete) the bridge of a running one.
SOCK="$WORK/run/pg-$$.sock"
if [ "${#SOCK}" -gt 100 ]; then
  echo "parity: result=ERROR unix socket path too long (${#SOCK} > 100): $SOCK"
  exit 2
fi
rm -f "$SOCK"
socat "UNIX-LISTEN:$SOCK,fork,mode=600" "TCP:$DB_HOST:$DB_PORT" &
BRIDGE=$!
cleanup() { kill "$BRIDGE" 2>/dev/null || true; wait "$BRIDGE" 2>/dev/null || true; rm -f "$SOCK"; }
trap cleanup EXIT INT TERM
for _ in $(seq 1 50); do [ -S "$SOCK" ] && break; sleep 0.1; done
[ -S "$SOCK" ] || { echo "parity: result=ERROR postgres bridge did not come up"; exit 2; }

set +e
unshare --user --map-root-user --net --mount --pid --fork --kill-child \
  bash "$HERE/lib/netns-enter.sh" "$SOCK" "$DB_PORT" python3 "$HERE/harness.py" --inner "$@"
status=$?
set -e
exit "$status"
