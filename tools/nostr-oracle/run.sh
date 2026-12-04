#!/usr/bin/env bash
# Regenerates tests/fixtures/nostr_publish_vectors.json from the PHP portal (see step.php).
# Needs the parity Postgres (127.0.0.1:5433) with parity_base (or the database named in
# ORACLE_TEMPLATE), and the PHP checkout in PARITY_OLD_ROOT (default ../einundzwanzig-portal). The signing key is generated here, kept in
# this process's environment only, and discarded; the fixture keeps its public key alone.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
old=${PARITY_OLD_ROOT:-../einundzwanzig-portal}
[[ $old = /* ]] || old="$root/$old"
old=$(cd "$old" && pwd)
scenario="$root/tests/fixtures/nostr_publish_scenario.json"
out="$root/tests/fixtures/nostr_publish_vectors.json"
db="nostr_oracle_$$"
template=${ORACLE_TEMPLATE:-parity_base}
work=$(mktemp -d)
trap 'rm -rf "$work"; PGPASSWORD=parity psql -h 127.0.0.1 -p 5433 -U parity -d postgres -qc "DROP DATABASE IF EXISTS $db" >/dev/null' EXIT

PGPASSWORD=parity psql -h 127.0.0.1 -p 5433 -U parity -d postgres -qc "CREATE DATABASE $db TEMPLATE $template" >/dev/null
mkdir "$work/env"

export ORACLE_DB=$db
export ORACLE_APP_KEY="base64:$(head -c 32 /dev/urandom | base64)"
ORACLE_NOSTR_KEY=$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')
export ORACLE_NOSTR_KEY

for name in $(python3 -I -c 'import json,sys; print(" ".join(json.load(open(sys.argv[1]))["scenarios"]))' "$scenario"); do
    steps=$(python3 -I -c 'import json,sys; print(len(json.load(open(sys.argv[1]))["scenarios"][sys.argv[2]]))' "$scenario" "$name")
    for ((i = 0; i < steps; i++)); do
        php "$root/tools/nostr-oracle/step.php" "$old" "$scenario" "$name" "$i" "$work/env" 2>"$work/$name.$i.log" >"$work/$name.$i.json" || {
            echo "step $name #$i failed:" >&2
            cat "$work/$name.$i.log" >&2
            exit 1
        }
    done
done

python3 -I - "$scenario" "$work" "$out" "$(git -C "$old" rev-parse HEAD)" <<'PY'
import json, sys
scenario_file, work, out, commit = sys.argv[1:]
scenarios = json.load(open(scenario_file))["scenarios"]
vectors = {"old_commit": commit, "scenarios": {}}
for name, steps in scenarios.items():
    results = [json.load(open(f"{work}/{name}.{i}.json")) for i in range(len(steps))]
    vectors["pubkey"] = results[0].pop("oracle_pubkey")
    vectors["npub"] = results[0].pop("oracle_npub")
    for result in results:
        result.pop("oracle_pubkey", None)
        result.pop("oracle_npub", None)
    vectors["scenarios"][name] = results
with open(out, "w") as f:
    json.dump(vectors, f, ensure_ascii=False, indent=1)
    f.write("\n")
PY
echo "wrote $out"
