"""DB-state diff for write scenarios (test-strategy 1.5): what a request sequence did to the database.

Each scenario owns three clones of the same TEMPLATE with the same fixtures: `r` (reference, never
served), `a` (left app) and `b` (right app). After both sides ran, a whole-schema hash per table finds the
tables a side touched; for those, per-row hashes against `r` give the deltas of each side (inserted,
updated, deleted rows), and the deltas of left and right are compared row by row after normalization.

Pairing. Rows that existed before are paired by primary key. Inserted rows are paired by primary key
when both sides inserted the same key set, otherwise in key order; every pair whose keys differ is one
`id-allocation` difference (ids are public: `api_changes.id` IS the change-feed sequence), and foreign
key columns of the other paired rows are translated through that id map before they are compared, so
one shifted id is reported once and not again in every row that points to it. Tables without a primary
key (pivots) are compared as multisets of normalized rows.

Normalizations (NORMALIZATIONS) apply to both sides alike and only to values a side WROTE:
- timestamp columns, and NOW_FIELDS / *_iso keys inside json columns, inside the side's own write window
  [first request - 1 s, end of its queue drain + 1 s] -> "<now>"; outside it they stay strict;
- uuid columns -> "<uuid>" when the value is new (inserted row, or changed against `r`);
- RANDOM_COLUMNS (token hashes, encrypted secrets) -> "<random:...>" when new and of the documented shape;
- RANDOM_PATTERNS in text and json values (the guest RSVP key anon_<session id>).
Excluded tables: EXCLUDED (sessions, cache, migrations, queue bookkeeping); `jobs` and `failed_jobs` are
compared as (job class, queue) lists instead, because their payloads carry uuids and timestamps by design.
"""

from __future__ import annotations

import datetime as dt
import json
import re

from . import diff as diff_mod
from .laravel_crypto import ENCRYPTED_SHAPE

# NEW's queue tables carry a queue_ prefix (NEW database/migrations/2026_12_02_120000_create_queue_tables.rs;
# schema-exclusions.json lists them as new-only). Like OLD's jobs/failed_jobs they are compared after the drain
# as (job, queue) lists (queue_summary), never row by row.
NEW_QUEUE_TABLES = {"queue_jobs", "queue_failed_jobs", "queue_job_batches", "queue_job_batch_jobs"}
EXCLUDED = {"sessions", "cache", "cache_locks", "migrations", "jobs", "failed_jobs", "job_batches"} | NEW_QUEUE_TABLES
# Tables a write may touch beyond the ones a scenario declares: the change log and its fan-out, and the
# token bookkeeping of every authenticated API request (Sanctum stamps last_used_at).
ALWAYS_ALLOWED = {"api_changes", "webhook_deliveries", "webhook_subscriptions", "personal_access_tokens", "media"}
TIMESTAMP_TYPES = {"timestamp without time zone", "timestamp with time zone"}
JSON_TYPES = {"json", "jsonb"}
RANDOM_COLUMNS = {
    # OLD laravel/sanctum HasApiTokens::createToken(): 'token' => hash('sha256', $plainTextToken)
    ("personal_access_tokens", "token"): re.compile(r"^[0-9a-f]{64}$"),
    # WebhookSubscription 'secret' => 'encrypted' (Crypt::encryptString, random IV)
    ("webhook_subscriptions", "secret"): ENCRYPTED_SHAPE,
    # Laravel's remember token: Str::random(60)
    ("users", "remember_token"): re.compile(r"^[A-Za-z0-9]{60}$"),
    # OLD User::configureCipherSweet(): email and public_key are CipherSweet fields, re-encrypted with a
    # random nonce on every save. Their plaintext equality is still checked: the blind indexes in
    # `blind_indexes` are deterministic HMACs of the plaintext and are compared strictly.
    ("users", "email"): re.compile(r"^nacl:[A-Za-z0-9_\-=]+$"),
    ("users", "public_key"): re.compile(r"^nacl:[A-Za-z0-9_\-=]+$"),
    # OLD upload controllers: addMedia($request->file('file')->getRealPath()) stores PHP's upload temp name
    # (php + random characters, e.g. php613agmg84qph59J74Mp) as the media file name.
    ("media", "file_name"): re.compile(r"^php[A-Za-z0-9]{6,}$"),
    # OLD auth.login mount(): k1 = bin2hex(str()->random(32)); LnurlAuthController stores it as LoginKey.k1.
    ("login_keys", "k1"): re.compile(r"^[0-9a-f]{64}$"),
}
# Passport (league/oauth2-server generateUniqueIdentifier: bin2hex(random_bytes(40))) and laravel/mcp's client
# registration (a uuid primary key) key their rows with random ids: inserted rows of these tables are paired by
# content instead of by key, and a pair of two keys of the documented shape is no id-allocation difference.
OAUTH_ID = re.compile(r"^[0-9a-f]{80}$")
UUID = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")
RANDOM_KEYS = {"oauth_auth_codes": OAUTH_ID, "oauth_access_tokens": OAUTH_ID, "oauth_refresh_tokens": OAUTH_ID,
               "oauth_device_codes": OAUTH_ID, "oauth_clients": UUID}
RANDOM_COLUMNS.update({
    # The access token a refresh token belongs to (no foreign key constraint, so no id map translates it).
    ("oauth_refresh_tokens", "access_token_id"): OAUTH_ID,
    # Passport DeviceCodeGrant::generateUserCode(): eight characters of BCDFGHJKLMNPQRSTVWXZ.
    ("oauth_device_codes", "user_code"): re.compile(r"^[BCDFGHJKLMNPQRSTVWXZ]{8}$"),
})
# Expiry columns written as now + a fixed lifetime (Passport tokensExpireIn 8 h, refreshTokensExpireIn 14 days,
# the auth code and device code grants' PT10M): -> <now+lifetime> when value - lifetime is inside the window.
EXPIRY_COLUMNS = {("oauth_access_tokens", "expires_at"): 8 * 3600, ("oauth_refresh_tokens", "expires_at"): 14 * 86400,
                  ("oauth_auth_codes", "expires_at"): 600, ("oauth_device_codes", "expires_at"): 600}
# Random only when the row is new: an existing user's 10-character name must still compare strictly.
RANDOM_ON_INSERT = {
    # OLD NostrLogin::findOrCreateUser / LnurlAuthController::findOrCreateUser: 'name' => str()->random(10)
    ("users", "name"): re.compile(r"^[A-Za-z0-9]{10}$"),
}
RANDOM_PATTERNS = [
    # OLD MeetupEvent RSVP key of a guest: 'anon_'.session()->getId() (session ids: Str::random(40)).
    (re.compile(r"anon_[A-Za-z0-9]{40}\|"), "anon_<session>|"),
]
# Polymorphic references: (table, type column, id column) -> referenced table by type value.
MORPH_TABLES = {
    "App\\Models\\User": "users", "App\\Models\\Meetup": "meetups", "App\\Models\\MeetupEvent": "meetup_events",
    "App\\Models\\Course": "courses", "App\\Models\\CourseEvent": "course_events", "App\\Models\\Lecturer": "lecturers",
    "App\\Models\\City": "cities", "App\\Models\\Tag": "tags", "App\\Models\\SelfHostedService": "self_hosted_services",
    "meetup": "meetups", "meetup-event": "meetup_events", "course": "courses", "course-event": "course_events",
    "lecturer": "lecturers", "city": "cities",
}
MORPHS = [("media", "model_type", "model_id"), ("taggables", "taggable_type", "taggable_id"),
          ("api_changes", "resource", "resource_id"), ("personal_access_tokens", "tokenable_type", "tokenable_id"),
          ("model_has_roles", "model_type", "model_id"), ("model_has_permissions", "model_type", "model_id")]

NORMALIZATIONS = {
    "db-now": "timestamp columns and NOW_FIELDS/*_iso keys in json columns -> <now> inside the side's write window "
              "[first request - 1 s, end of its queue drain + 1 s]; strict outside it",
    "db-uuid": "uuid columns -> <uuid> when the value is new (inserted row or changed against the reference clone)",
    "db-random-columns": "personal_access_tokens.token, webhook_subscriptions.secret, users.remember_token, users.email, "
                         "users.public_key, media.file_name, login_keys.k1 -> <random:...> when new and of the documented shape (sha256 "
                         "hex, Laravel ciphertext, Str::random(60), CipherSweet nacl:, PHP upload temp name, 64 hex k1); plaintext equality of the CipherSweet fields "
                         "is covered by the strict blind_indexes comparison",
    "db-random-on-insert": "users.name of an INSERTED row -> <random:name> when it has the shape of str()->random(10) "
                           "(accounts created by a Nostr or Lightning login); names of existing rows stay strict",
    "db-anon-rsvp": "anon_<40 alphanumerics>| (guest RSVP key from the session id) -> anon_<session>|",
    "db-oauth-random": "oauth_* rows keyed by random ids (80 hex, uuid) paired by normalized content, not by key; "
                       "oauth_refresh_tokens.access_token_id and oauth_device_codes.user_code -> <random:...>; "
                       "Passport expires_at -> <now+lifetime> when expires_at - lifetime lies in the write window",
    "db-id-map": "inserted rows paired by key, else in key order; differing keys are one id-allocation difference "
                 "per pair and foreign keys of the paired rows are translated through the id map",
    "db-excluded": "sessions, cache, cache_locks, migrations, job_batches not compared; jobs and failed_jobs "
                   "compared as (job class, queue) lists",
}


def _ident(name):
    return '"' + name.replace('"', '""') + '"'


class Catalog:
    """Tables, columns, primary keys and single-column foreign keys of one clone (identical on all three)."""

    def __init__(self, db, database):
        self.columns = {}
        for table, column, data_type in db.rows(database, """
                select c.table_name, c.column_name, c.data_type from information_schema.columns c
                join information_schema.tables t on t.table_schema = c.table_schema and t.table_name = c.table_name
                where c.table_schema = 'public' and t.table_type = 'BASE TABLE' order by c.table_name, c.ordinal_position"""):
            self.columns.setdefault(table, {})[column] = data_type
        self.primary_keys = {}
        for table, column in db.rows(database, """
                select c.relname, a.attname from pg_index i join pg_class c on c.oid = i.indrelid
                join pg_namespace n on n.oid = c.relnamespace
                join lateral unnest(i.indkey) with ordinality k(attnum, ord) on true
                join pg_attribute a on a.attrelid = c.oid and a.attnum = k.attnum
                where i.indisprimary and n.nspname = 'public' order by c.relname, k.ord"""):
            self.primary_keys.setdefault(table, []).append(column)
        self.foreign_keys = {}
        for table, column, target in db.rows(database, """
                select c.relname, a.attname, f.relname from pg_constraint k join pg_class c on c.oid = k.conrelid
                join pg_class f on f.oid = k.confrelid join pg_namespace n on n.oid = c.relnamespace
                join pg_attribute a on a.attrelid = c.oid and a.attnum = k.conkey[1]
                where k.contype = 'f' and array_length(k.conkey, 1) = 1 and n.nspname = 'public'"""):
            self.foreign_keys[(table, column)] = target

    def tables(self):
        return sorted(self.columns)

    def key_expr(self, table):
        pk = self.primary_keys.get(table)
        if not pk:
            return None
        return "json_build_array(" + ", ".join(_ident(c) for c in pk) + ")::text"


def table_hashes(db, database, catalog):
    """{table: md5 over the sorted row hashes} for every table not EXCLUDED (one statement)."""
    parts = [f"select {repr_sql(t)}, coalesce(md5(string_agg(md5(x::text), '' order by md5(x::text))), '') "
             f"from {_ident(t)} x" for t in catalog.tables() if t not in EXCLUDED]
    return {t: h for t, h in db.rows(database, " union all ".join(parts))}


def repr_sql(text):
    return "'" + text.replace("'", "''") + "'"


def row_hashes(db, database, catalog, table):
    """{key: row md5} for a table with a primary key; {row md5: count} (as key '#<md5>') without one."""
    key = catalog.key_expr(table)
    if key is None:
        out = {}
        for h, n in db.rows(database, f"select md5(x::text), count(*) from {_ident(table)} x group by 1"):
            out[f"#{h}"] = int(n)
        return out
    return {k: h for k, h in db.rows(database, f"select {key}, md5(x::text) from {_ident(table)} x")}


def fetch_rows(db, database, catalog, table, keys):
    """{key: row dict} for the given keys (json numbers kept as their text, so 12.50 stays 12.50)."""
    if not keys:
        return {}
    key = catalog.key_expr(table)
    out = {}
    keys = sorted(keys)
    for i in range(0, len(keys), 500):
        chunk = ", ".join(repr_sql(k) for k in keys[i:i + 500])
        if key is None:
            hashes = ", ".join(repr_sql(k[1:]) for k in keys[i:i + 500])
            sql = (f"select coalesce(json_agg(json_build_array('#' || md5(x::text), x)), '[]') from {_ident(table)} x "
                   f"where md5(x::text) in ({hashes})")
        else:
            sql = (f"select coalesce(json_agg(json_build_array({key}, x)), '[]') from {_ident(table)} x "
                   f"where {key} in ({chunk})")
        raw = db.execute(database, sql)
        for k, row in json.loads(raw, parse_float=str):
            out.setdefault(k, row)
    return out


def queue_summary(db, database, kind="old"):
    """Pending and failed jobs as sorted (job, queue[, exception class]) lists.

    OLD: jobs/failed_jobs, job = payload displayName (the PHP class). NEW: queue_jobs/queue_failed_jobs,
    job = payload displayName when NEW sets one (laravel-rust Dispatch::display_name), else payload "job"
    (the Rust type). Setting display_name to the PHP class name makes a failed job compare equal across apps."""
    if kind == "old":
        jobs_sql = "select payload::json->>'displayName', queue from jobs order by 1, 2"
        failed_sql = ("select payload::json->>'displayName', queue, split_part(exception, ':', 1) "
                      "from failed_jobs order by 1, 2, 3")
    else:
        name = "coalesce(payload::json->>'displayName', payload::json->>'job')"
        jobs_sql = f"select {name}, queue from queue_jobs order by 1, 2"
        failed_sql = f"select {name}, queue, split_part(error, ':', 1) from queue_failed_jobs order by 1, 2, 3"
    return {"jobs": [list(r) for r in db.rows(database, jobs_sql)],
            "failed_jobs": [list(r) for r in db.rows(database, failed_sql)]}


def extra_tables(db, database, catalog):
    """Tables a side has that the reference clone lacks and EXCLUDED does not name (a write NEW made into a
    table OLD does not have would otherwise go unseen)."""
    names = {r[0] for r in db.rows(database, "select table_name from information_schema.tables "
                                             "where table_schema = 'public' and table_type = 'BASE TABLE'")}
    return sorted(names - set(catalog.columns) - EXCLUDED)


class SideDelta:
    """What one side changed in one table against the reference clone."""

    def __init__(self, ref, side):
        if any(k.startswith("#") for k in list(ref) + list(side)):
            self.multiset = True
            self.inserted = {k: side[k] - ref.get(k, 0) for k in side if side[k] > ref.get(k, 0)}
            self.deleted = {k: ref[k] - side.get(k, 0) for k in ref if ref[k] > side.get(k, 0)}
            self.updated = set()
        else:
            self.multiset = False
            self.inserted = {k: 1 for k in side if k not in ref}
            self.deleted = {k: 1 for k in ref if k not in side}
            self.updated = {k for k in side if k in ref and side[k] != ref[k]}

    def touched(self):
        return bool(self.inserted or self.deleted or self.updated)


def _key_order(key):
    """Sort keys like their primary key values: '[12]' before '[100]'."""
    try:
        return [(0, v, "") if isinstance(v, (int, float)) else (1, 0, str(v)) for v in json.loads(key)]
    except (ValueError, TypeError):
        return [(1, 0, key)]


class Normalizer:
    def __init__(self, catalog, table, window):
        self.types = catalog.columns.get(table, {})
        self.table, self.window = table, window

    def _in_window(self, value):
        ts = diff_mod._parse_iso(value)
        return ts is not None and self.window[0] - 1.0 <= ts <= self.window[1] + 1.0

    def text(self, value):
        if isinstance(value, str):
            for pattern, replacement in RANDOM_PATTERNS:
                value = pattern.sub(replacement, value)
            return value
        if isinstance(value, dict):
            return {k: self.text(v) for k, v in value.items()}
        if isinstance(value, list):
            return [self.text(v) for v in value]
        return value

    def row(self, row, ref_row=None):
        out = {}
        for column, value in row.items():
            data_type = self.types.get(column, "")
            new = ref_row is None or ref_row.get(column) != value
            lifetime = EXPIRY_COLUMNS.get((self.table, column))
            if data_type in TIMESTAMP_TYPES and new and self._in_window(value):
                value = "<now>"
            elif lifetime and new and diff_mod._parse_iso(value) is not None \
                    and self.window[0] - 1.0 <= diff_mod._parse_iso(value) - lifetime <= self.window[1] + 1.0:
                value = f"<now+{lifetime}s>"
            elif data_type in JSON_TYPES and new:
                value = self.text(diff_mod.normalize_now_fields(value, self.window[0], self.window[1]))
            elif data_type == "uuid" and new and value is not None:
                value = "<uuid>"
            elif (self.table, column) in RANDOM_COLUMNS and new and isinstance(value, str) \
                    and RANDOM_COLUMNS[(self.table, column)].match(value):
                value = f"<random:{column}>"
            elif (self.table, column) in RANDOM_ON_INSERT and ref_row is None and isinstance(value, str) \
                    and RANDOM_ON_INSERT[(self.table, column)].match(value):
                value = f"<random:{column}>"
            elif isinstance(value, str) and new:
                value = self.text(value)
            out[column] = value
        return out


def _morph_target(table, column, row):
    for t, type_col, id_col in MORPHS:
        if t == table and id_col == column:
            return MORPH_TABLES.get(row.get(type_col))
    return None


def _translate(catalog, table, row, id_maps):
    """Right-side foreign keys rewritten into left ids through the id maps of the referenced tables."""
    out = dict(row)
    for column, value in row.items():
        target = catalog.foreign_keys.get((table, column)) or _morph_target(table, column, row)
        if target and value is not None:
            mapped = id_maps.get(target, {}).get(json.dumps([value]))
            if mapped is not None:
                out[column] = json.loads(mapped)[0]
    return out


def _row_diffs(left, right, base):
    """One difference per differing column; a JSON column (object or array on both sides) reports each differing
    leaf as `<column><path>` (e.g. `payload.data.location`), so an accepted entry can name one field of it instead
    of pinning the whole document. A type change at the top (array vs object) stays the column itself."""
    for column in sorted(set(left) | set(right)):
        lv, rv = left.get(column, "<missing>"), right.get(column, "<missing>")
        if diff_mod.strict_equal(lv, rv):
            continue
        if isinstance(lv, (dict, list)) and isinstance(rv, (dict, list)):
            for path, _detail, a, b in diff_mod.json_diff(lv, rv):
                yield {**base, "column": column + path[1:], "left": a, "right": b}
        else:
            yield {**base, "column": column, "left": lv, "right": rv}


def _content_order(db, database, catalog, table, keys, window):
    """Inserted keys of a random-key table ordered by their normalized rows without the key."""
    rows = fetch_rows(db, database, catalog, table, set(keys))
    norm = Normalizer(catalog, table, window)
    pk = set(catalog.primary_keys.get(table, []))
    signature = lambda k: json.dumps({c: v for c, v in norm.row(rows[k]).items() if c not in pk}, sort_keys=True)
    return sorted(keys, key=signature)


def _random_key_pair(pattern, left, right):
    try:
        values = json.loads(left) + json.loads(right)
    except (ValueError, TypeError):
        return False
    return all(isinstance(v, str) and pattern.match(v) for v in values)


def compare_state(db, catalog, dbs, windows, before):
    """Compare the deltas of left and right against the reference clone.

    dbs: {"ref", "left", "right"} database names; windows: {"left": (t0, t1), "right": (t0, t1)};
    before: table hashes taken on the reference clone. Returns (differences, facts)."""
    after = {side: table_hashes(db, dbs[side], catalog) for side in ("left", "right")}
    touched = {side: sorted(t for t in after[side] if after[side][t] != before.get(t)) for side in after}
    differences, facts = [], {"touched": touched, "inserted": {}, "id_maps": {}}
    id_maps = {}
    tables = sorted(set(touched["left"]) | set(touched["right"]))
    hashes = {}
    for table in tables:
        hashes[table] = {s: row_hashes(db, dbs[s], catalog, table) for s in ("ref", "left", "right")}
    deltas = {t: {s: SideDelta(hashes[t]["ref"], hashes[t][s]) for s in ("left", "right")} for t in tables}
    # Id maps first: foreign keys of every table are translated through them.
    pairs = {}
    for table in tables:
        dl, dr = deltas[table]["left"], deltas[table]["right"]
        if dl.multiset:
            facts["inserted"][table] = [sum(dl.inserted.values()), sum(dr.inserted.values())]
            continue
        lk, rk = sorted(dl.inserted, key=_key_order), sorted(dr.inserted, key=_key_order)
        facts["inserted"][table] = [len(lk), len(rk)]
        random_key = RANDOM_KEYS.get(table)
        if random_key and set(lk) != set(rk):
            lk, rk = (_content_order(db, dbs[s], catalog, table, keys, windows[s])
                      for s, keys in (("left", lk), ("right", rk)))
        if set(lk) == set(rk):
            pairs[table] = [(k, k) for k in lk]
        else:
            pairs[table] = list(zip(lk, rk))
            if len(lk) != len(rk):
                differences.append({"where": f"db:{table}", "kind": "inserted-count", "key": "", "column": "",
                                    "left": len(lk), "right": len(rk)})
        id_maps[table] = {r: l for l, r in pairs[table] if l != r}
        for l, r in pairs[table]:
            if l != r and not (random_key and _random_key_pair(random_key, l, r)):
                differences.append({"where": f"db:{table}", "kind": "id-allocation", "key": l, "column": "",
                                    "left": l, "right": r})
    facts["id_maps"] = {t: m for t, m in id_maps.items() if m}
    for table in tables:
        dl, dr = deltas[table]["left"], deltas[table]["right"]
        norm = {s: Normalizer(catalog, table, windows[s]) for s in ("left", "right")}
        if dl.multiset:
            rows = {s: fetch_rows(db, dbs[s], catalog, table, set(deltas[table][s].inserted)) for s in ("left", "right")}
            ins = {}
            for s in ("left", "right"):
                bag = []
                for key, count in deltas[table][s].inserted.items():
                    row = norm[s].row(rows[s][key])
                    if s == "right":
                        row = _translate(catalog, table, row, id_maps)
                    bag.extend([json.dumps(row, sort_keys=True)] * count)
                ins[s] = sorted(bag)
            if ins["left"] != ins["right"]:
                differences.append({"where": f"db:{table}", "kind": "inserted-rows", "key": "", "column": "",
                                    "left": ins["left"], "right": ins["right"]})
            if dl.deleted != dr.deleted:
                differences.append({"where": f"db:{table}", "kind": "deleted-rows", "key": "", "column": "",
                                    "left": sorted(dl.deleted), "right": sorted(dr.deleted)})
            continue
        for key in sorted(set(dl.deleted) ^ set(dr.deleted), key=_key_order):
            differences.append({"where": f"db:{table}", "kind": "deleted", "key": key, "column": "",
                                "left": key in dl.deleted, "right": key in dr.deleted})
        updated = sorted((dl.updated | dr.updated) - set(dl.deleted) - set(dr.deleted), key=_key_order)
        ref_rows = fetch_rows(db, dbs["ref"], catalog, table, set(updated))
        left_rows = fetch_rows(db, dbs["left"], catalog, table, set(updated) | {l for l, _ in pairs.get(table, [])})
        right_rows = fetch_rows(db, dbs["right"], catalog, table, set(updated) | {r for _, r in pairs.get(table, [])})
        for key in updated:
            l = norm["left"].row(left_rows[key], ref_rows.get(key))
            r = _translate(catalog, table, norm["right"].row(right_rows[key], ref_rows.get(key)), id_maps)
            differences.extend(_row_diffs(l, r, {"where": f"db:{table}", "kind": "updated", "key": key}))
        pk = catalog.primary_keys.get(table, [])
        for lkey, rkey in pairs.get(table, []):
            l = norm["left"].row(left_rows[lkey])
            r = _translate(catalog, table, norm["right"].row(right_rows[rkey]), id_maps)
            for column in pk:
                r[column] = l.get(column) if lkey != rkey else r[column]
            differences.extend(_row_diffs(l, r, {"where": f"db:{table}", "kind": "inserted", "key": lkey}))
    return differences, facts


def ts_sql(epoch):
    """A naive UTC timestamp literal (Laravel stores naive UTC with TZ=UTC)."""
    return "'" + dt.datetime.fromtimestamp(epoch, dt.timezone.utc).strftime("%Y-%m-%d %H:%M:%S") + "'"
