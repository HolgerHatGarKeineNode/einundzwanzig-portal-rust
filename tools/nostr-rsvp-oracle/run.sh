#!/usr/bin/env bash
# Regenerates tests/fixtures/nostr_rsvp_fold_vectors.json from the PHP portal's NostrRsvpFold (see
# fold.php). Needs the PHP checkout in PARITY_OLD_ROOT (default ../einundzwanzig-portal) with its
# vendor directory. Runs in a network namespace of its own with no interfaces, so nothing can
# leave the machine.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
old=${PARITY_OLD_ROOT:-../einundzwanzig-portal}
[[ $old = /* ]] || old="$root/$old"
old=$(cd "$old" && pwd)

unshare -rn php "$root/tools/nostr-rsvp-oracle/fold.php" "$old" >"$root/tests/fixtures/nostr_rsvp_fold_vectors.json"
echo "wrote tests/fixtures/nostr_rsvp_fold_vectors.json"
