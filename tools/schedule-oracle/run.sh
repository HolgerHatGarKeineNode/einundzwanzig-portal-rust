#!/usr/bin/env bash
# Regenerates tests/fixtures/schedule_old.json from the PHP portal's routes/console.php (see
# list.php). Needs the PHP checkout in PARITY_OLD_ROOT (default ../einundzwanzig-portal); it boots
# from an empty environment with a throwaway APP_KEY and an in-memory database.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
old=${PARITY_OLD_ROOT:-../einundzwanzig-portal}
[[ $old = /* ]] || old="$root/$old"
old=$(cd "$old" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

ORACLE_APP_KEY="base64:$(head -c 32 /dev/urandom | base64)" \
    php "$root/tools/schedule-oracle/list.php" "$old" "$work" >"$root/tests/fixtures/schedule_old.json"
echo "wrote tests/fixtures/schedule_old.json"
