"""compat-sanctum: tokens minted the way the PHP portal minted them must authenticate the same way on the
reference and the candidate (tokens issued before the cutover stay in production).

The PHP portal (laravel/sanctum v4.3.3, einundzwanzig-portal vendor/laravel/sanctum/src/HasApiTokens.php):
  createToken(): 'token' => hash('sha256', $plainTextToken),
                 return new NewAccessToken($token, $token->getKey().'|'.$plainTextToken);
  generateTokenString(): config('sanctum.token_prefix', '') . Str::random(40) . hash('crc32b', $tokenEntropy)
It had no config/sanctum.php, so the package defaults apply: token_prefix '' and expiration null
(no global expiry); a per-token expires_at is still honored (src/Guard.php isValidAccessToken:
"! $accessToken->expires_at || ! $accessToken->expires_at->isPast()"). It had no morph map, so
tokenable_type is the class name App\\Models\\User.

The same token rows go into both clones (same ids, same hashes), each app reads its own clone.
Every case states the status the reference must return; a case whose reference status differs fails the
run (calibration), so a broken mint cannot pass as "both sides said 401".
"""

from __future__ import annotations

import hashlib
import json
import secrets
import string
import zlib

ROUTE = "GET|HEAD api/user"
TARGET = "/api/user"
USER_TYPE = "App\\Models\\User"
LECTURER_TYPE = "App\\Models\\Lecturer"
JSON = {"Accept": "application/json"}
ALPHANUM = string.ascii_letters + string.digits


def crc32b(text):
    """PHP hash('crc32b', $text): CRC-32 (ISO-HDLC) as 8 lowercase hex digits."""
    return format(zlib.crc32(text.encode()), "08x")


def plaintext(rand=secrets.choice):
    """Str::random(40) . hash('crc32b', entropy): 40 alphanumerics plus 8 lowercase hex digits."""
    entropy = "".join(rand(ALPHANUM) for _ in range(40))
    return entropy + crc32b(entropy)


def token_hash(plain):
    return hashlib.sha256(plain.encode()).hexdigest()


def plan_tokens(first_id, user, other_user, lecturer, missing_user):
    """The token rows to mint. `revoked` is inserted and deleted again (Sanctum's revoke = delete)."""
    specs = [("valid", USER_TYPE, user, None), ("future", USER_TYPE, user, "+1 day"),
             ("expired", USER_TYPE, user, "-1 day"), ("revoked", USER_TYPE, user, None),
             ("other-user", USER_TYPE, other_user, None), ("lecturer", LECTURER_TYPE, lecturer, None),
             ("orphan", USER_TYPE, missing_user, None)]
    tokens = {}
    for offset, (name, ttype, tid, expires) in enumerate(specs):
        plain = plaintext()
        tokens[name] = {"id": first_id + offset, "plain": plain, "hash": token_hash(plain), "tokenable_type": ttype,
                        "tokenable_id": tid, "expires": expires, "bearer": f"{first_id + offset}|{plain}"}
    return tokens


def _sql_str(value):
    return "'" + str(value).replace("'", "''") + "'"


def mint_sql(tokens):
    rows = []
    for name, t in tokens.items():
        # Naive UTC like Laravel's timestamps; +-1 day keeps the case clear of any app-timezone offset.
        expires = "null" if t["expires"] is None else f"(now() at time zone 'utc') + interval {_sql_str(t['expires'])}"
        rows.append(f"({t['id']}, {_sql_str(t['tokenable_type'])}, {t['tokenable_id']}, {_sql_str('parity-' + name)}, "
                    f"{_sql_str(t['hash'])}, '[\"*\"]', null, {expires}, now() at time zone 'utc', now() at time zone 'utc')")
    sql = ("INSERT INTO personal_access_tokens (id, tokenable_type, tokenable_id, name, token, abilities, last_used_at, "
           "expires_at, created_at, updated_at) VALUES " + ", ".join(rows) + ";")
    return sql + f" DELETE FROM personal_access_tokens WHERE id = {tokens['revoked']['id']};"


def cases(tokens, user, other_user):
    """(id, headers, reference status, user id the reference must return or None)."""
    valid, other = tokens["valid"], tokens["other-user"]
    bearer = lambda value: {**JSON, "Authorization": value}
    wrong_secret = plaintext()
    out = [
        ("valid", bearer(f"Bearer {valid['bearer']}"), 200, user),
        ("valid#plaintext-without-id", bearer(f"Bearer {valid['plain']}"), 200, user),
        ("valid#future-expiry", bearer(f"Bearer {tokens['future']['bearer']}"), 200, user),
        ("valid#other-user", bearer(f"Bearer {other['bearer']}"), 200, other_user),
        ("valid#lowercase-scheme", bearer(f"bearer {valid['bearer']}"), 200, user),
        # The PHP portal's Request::bearerToken() (laravel/framework v13.31.0, Http/Concerns/InteractsWithInput.php):
        # "$position = strripos($header, 'Bearer ');" ... "strstr($header, ',', true)": the LAST "Bearer "
        # anywhere in the header, case-insensitive, cut at the first comma, no trimming.
        ("valid#comma-suffix", bearer(f"Bearer {valid['bearer']}, parity"), 200, user),
        ("valid#after-other-scheme", bearer(f"Basic cGFyaXR5OnBhcml0eQ==, Bearer {valid['bearer']}"), 200, user),
        ("malformed#double-space", bearer(f"Bearer  {valid['bearer']}"), 401, None),
        ("valid#no-accept", {"Authorization": f"Bearer {valid['bearer']}"}, 200, user),
        ("wrong-secret", bearer(f"Bearer {valid['id']}|{wrong_secret}"), 401, None),
        ("secret-of-another-token", bearer(f"Bearer {valid['id']}|{other['plain']}"), 401, None),
        ("unknown-id", bearer(f"Bearer {max(t['id'] for t in tokens.values()) + 1000}|{valid['plain']}"), 401, None),
        ("revoked", bearer(f"Bearer {tokens['revoked']['bearer']}"), 401, None),
        ("expired", bearer(f"Bearer {tokens['expired']['bearer']}"), 401, None),
        ("tokenable-not-a-user", bearer(f"Bearer {tokens['lecturer']['bearer']}"), 401, None),
        ("tokenable-missing", bearer(f"Bearer {tokens['orphan']['bearer']}"), 401, None),
        ("no-authorization", dict(JSON), 401, None),
        ("malformed#scheme-only", bearer("Bearer"), 401, None),
        ("malformed#empty-token", bearer("Bearer "), 401, None),
        ("malformed#basic", bearer("Basic cGFyaXR5OnBhcml0eQ=="), 401, None),
        ("malformed#non-numeric-id", bearer(f"Bearer x{valid['id']}|{valid['plain']}"), 401, None),
        ("malformed#empty-secret", bearer(f"Bearer {valid['id']}|"), 401, None),
        ("malformed#zero", bearer("Bearer 0"), 401, None),
        ("malformed#token-scheme", bearer(f"Token {valid['bearer']}"), 401, None),
        # Without Accept the app still answers 401 JSON; the PHP portal redirected to /login (docs/deviations.md).
        ("wrong-secret#no-accept", {"Authorization": f"Bearer {valid['id']}|{wrong_secret}"}, 401, None),
    ]
    return out


def requests_for(case_list):
    return [{"id": f"compat-sanctum:{cid}", "route": ROUTE, "method": "GET", "target": TARGET, "headers": headers,
             "kind": "read", "expect_status": status, "expect_user": uid}
            for cid, headers, status, uid in case_list]


def calibration_failures(pairs):
    """Cases where the reference itself did not answer as the case states: the scenario, not the candidate,
    is broken."""
    failures = []
    for req, rid, _target, left, _right in pairs:
        if left["status"] != req["expect_status"]:
            failures.append({"request": rid, "expected_status": req["expect_status"], "reference_status": left["status"]})
            continue
        if req["expect_user"] is not None:
            try:
                got = json.loads(left["body"]).get("id")
            except (ValueError, AttributeError):
                got = None
            if got != req["expect_user"]:
                failures.append({"request": rid, "expected_user": req["expect_user"], "reference_user": got})
    return failures


def last_used_rows(db, database, tokens):
    ids = ",".join(str(t["id"]) for t in tokens.values())
    return {row[0]: row[1] for row in db.rows(database, f"select id, last_used_at is not null from personal_access_tokens "
                                                        f"where id in ({ids}) order by id")}


def db_differences(tokens, left_used, right_used):
    """Sanctum stamps last_used_at on every authenticated request: which tokens got stamped must match."""
    out = []
    for name, t in tokens.items():
        lv, rv = left_used.get(t["id"]), right_used.get(t["id"])
        if lv != rv:
            out.append({"token": name, "where": "db:personal_access_tokens.last_used_at is not null", "left": lv, "right": rv})
    return out


def verdict_line(report, pairs, calibration, db_diffs, elapsed):
    throttled = sum(1 for _, _, _, l, r in pairs for c in (l, r) if c["status"] == 429)
    report["throttled_responses"] = throttled
    n_diff = len(report["differences"]) + len(db_diffs)
    ok = (n_diff == 0 and not calibration and not report["stale_accepted"] and throttled == 0 and len(pairs) > 0)
    line = (f"parity: mode=compat-sanctum result={'PASS' if ok else 'FAIL'} cases={len(pairs)} differences={n_diff} "
            f"response_differences={len(report['differences'])} db_differences={len(db_diffs)} "
            f"calibration_failures={len(calibration)} accepted={len(report['accepted'])} "
            f"stale_accepted={len(report['stale_accepted'])} throttled={throttled} elapsed_s={elapsed:.0f}")
    return ok, line
