//! The account merge against a copy of the production dump, not the test database: run it on a
//! parity clone, e.g. `DATABASE_URL=<clone> cargo test --test dump_merge -- --ignored --nocapture`.
//! Every column that refers to a user is found in the catalog, so a table the merge doesn't know
//! shows up here instead of losing rows unnoticed. It prints counts and user ids only. The test
//! transaction rolls the merge back.

use std::collections::BTreeMap;

use app::login::merge;
use app::models::User;
use laravel::Application;
use laravel::db;

fn dump() -> Application {
    app::testing::environment().create()
}

/// Rows the merge deletes rather than moves: the loser's logins.
const DISCARDED: &[&str] = &[
    "sessions.user_id",
    "login_keys.user_id",
    "oauth_access_tokens.user_id",
    "oauth_auth_codes.user_id",
    "oauth_device_codes.user_id",
    "personal_access_tokens.tokenable",
    "blind_indexes.indexable",
];

/// Pivots where a row both accounts have collapses into the survivor's.
const DEDUPED: &[&str] = &[
    "meetup_user.user_id",
    "user_badges.user_id",
    "library_item_user.user_id",
    "model_has_roles.model",
    "model_has_permissions.model",
    "meetup_event_rsvp_times.user_id",
    "votes.user_id",
];

/// Columns neither PHP's merge nor this one moves: they keep pointing at the deleted account.
/// Every other polymorphic owner is one too, as in PHP.
const KNOWN_LEFTOVERS: &[&str] = &["teams.user_id", "action_events.user_id", "team_user.user_id"];

/// The polymorphic owners the merge handles.
const HANDLED_MORPHS: &[&str] = &[
    "personal_access_tokens.tokenable",
    "blind_indexes.indexable",
    "model_has_roles.model",
    "model_has_permissions.model",
];

#[derive(db::FromRow)]
struct Id {
    id: i64,
}

#[derive(db::FromRow)]
struct Reference {
    tbl: String,
    col: String,
    kind: String,
}

impl Reference {
    fn key(&self) -> String {
        format!("{}.{}", self.tbl, self.col)
    }

    fn morph(&self) -> bool {
        self.kind == "morph"
    }

    fn leftover(&self) -> bool {
        KNOWN_LEFTOVERS.contains(&self.key().as_str())
            || (self.morph() && !HANDLED_MORPHS.contains(&self.key().as_str()))
    }

    /// `WHERE` for the rows that point at `user` (or, with `None`, at a user that doesn't exist).
    fn condition(&self, user: Option<i64>) -> String {
        let table = ident(&self.tbl);
        let (value, morph_type) = if self.morph() {
            let morph_type = User::MORPH_TYPE.replace('\'', "''");
            (
                format!("{}_id", self.col),
                format!("{table}.{} = '{morph_type}' AND ", ident(&format!("{}_type", self.col))),
            )
        } else {
            (self.col.clone(), String::new())
        };
        let value = format!("{table}.{}", ident(&value));
        match user {
            Some(id) => format!("{morph_type}{value}::text = '{id}'"),
            None => format!(
                "{morph_type}{value} IS NOT NULL AND NOT EXISTS (SELECT 1 FROM users WHERE users.id::text = {value}::text)"
            ),
        }
    }
}

fn ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

async fn count(sql: String) -> laravel::Result<i64> {
    Ok(db::query!("SELECT pg_temp.count_rows({sql})")
        .scalar::<i64>()
        .await?
        .unwrap_or(0))
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Counts {
    loser: i64,
    survivor: i64,
    total: i64,
    dangling: i64,
}

async fn measure(reference: &Reference, loser: i64, survivor: i64) -> laravel::Result<Counts> {
    let from = format!("SELECT count(*) FROM {}", ident(&reference.tbl));
    Ok(Counts {
        loser: count(format!("{from} WHERE {}", reference.condition(Some(loser)))).await?,
        survivor: count(format!("{from} WHERE {}", reference.condition(Some(survivor)))).await?,
        total: count(from.clone()).await?,
        dangling: count(format!("{from} WHERE {}", reference.condition(None))).await?,
    })
}

async fn rsvp_markers(user: i64) -> laravel::Result<i64> {
    let needle = format!("%id_{user}|%");
    Ok(db::query!(
        "SELECT count(*) FROM meetup_events WHERE attendees::text LIKE {needle} OR might_attendees::text LIKE {needle}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0))
}

#[laravel::test(app = dump)]
#[ignore = "needs a parity clone of the dump"]
async fn merging_dump_accounts_moves_every_reference(_app: Application) -> laravel::Result<()> {
    db::query!(
        "CREATE FUNCTION pg_temp.count_rows(query text) RETURNS bigint LANGUAGE plpgsql AS
            $$ DECLARE result bigint; BEGIN EXECUTE query INTO result; RETURN result; END $$"
    )
    .unprepared()
    .await?;

    let references = db::query!(
        "SELECT c.conrelid::regclass::text AS tbl, a.attname::text AS col, 'fk:' || c.confdeltype::text AS kind
           FROM pg_constraint c
           JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = c.conkey[1]
          WHERE c.contype = 'f' AND c.confrelid = 'users'::regclass
         UNION
         SELECT table_name::text, column_name::text, 'plain'
           FROM information_schema.columns cols
          WHERE table_schema = current_schema() AND column_name IN ('user_id', 'created_by') AND table_name <> 'users'
            AND NOT EXISTS (
                SELECT 1 FROM pg_constraint c JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = c.conkey[1]
                 WHERE c.contype = 'f' AND c.conrelid::regclass::text = cols.table_name AND a.attname = cols.column_name)
         UNION
         SELECT t.table_name::text, left(t.column_name, -5)::text, 'morph'
           FROM information_schema.columns t
           JOIN information_schema.columns i
             ON i.table_schema = t.table_schema AND i.table_name = t.table_name AND i.column_name = left(t.column_name, -5) || '_id'
          WHERE t.table_schema = current_schema() AND t.column_name LIKE '%\\_type'
         ORDER BY 1, 2"
    )
    .select_as::<Reference>()
    .await?;
    let references: Vec<Reference> = references.into_iter().filter(|r| r.tbl != "merge_audits").collect();
    assert!(
        references.iter().any(|r| r.key() == "meetup_user.user_id"),
        "the catalog lists the references"
    );

    // The three Nostr-only accounts with the most references, each merged into the Lightning-only
    // account sharing the most of its meetups: memberships both hold exercise the dedupe.
    let losers = db::query!(
        "SELECT u.id FROM users u WHERE u.nostr IS NOT NULL AND u.public_key IS NULL
          ORDER BY (SELECT count(*) FROM meetup_user WHERE user_id = u.id)
                 + (SELECT count(*) FROM meetup_event_rsvp_times WHERE user_id = u.id)
                 + (SELECT count(*) FROM meetup_event_nostr_rsvps WHERE user_id = u.id)
                 + (SELECT count(*) FROM webhook_subscriptions WHERE user_id = u.id)
                 + (SELECT count(*) FROM api_changes WHERE user_id = u.id)
                 + (SELECT count(*) FROM meetups WHERE created_by = u.id)
                 + (SELECT count(*) FROM meetup_events WHERE created_by = u.id)
                 + (SELECT count(*) FROM cities WHERE created_by = u.id)
                 + (SELECT count(*) FROM course_events WHERE created_by = u.id)
                 + (SELECT count(*) FROM library_items WHERE created_by = u.id)
                 + (SELECT count(*) FROM tags WHERE created_by = u.id) DESC, u.id
          LIMIT 3"
    )
    .select_as::<Id>()
    .await?;
    assert!(!losers.is_empty(), "the dump has Nostr-only accounts");

    let mut failures = Vec::new();
    for Id { id: loser_id } in losers {
        let survivor_id = db::query!(
            "SELECT u.id FROM users u WHERE u.public_key IS NOT NULL AND u.nostr IS NULL
              ORDER BY (SELECT count(*) FROM meetup_user m WHERE m.user_id = u.id
                         AND m.meetup_id IN (SELECT meetup_id FROM meetup_user WHERE user_id = {loser_id})) DESC,
                       (SELECT count(*) FROM meetup_user m WHERE m.user_id = u.id) DESC, u.id
              LIMIT 1"
        )
        .scalar::<i64>()
        .await?
        .expect("the dump has a Lightning-only account");
        failures.extend(merge_and_check(&references, loser_id, survivor_id).await?);
    }
    assert!(failures.is_empty(), "{failures:#?}");

    Ok(())
}

/// Merges `loser_id` into `survivor_id` and returns what didn't add up.
async fn merge_and_check(references: &[Reference], loser_id: i64, survivor_id: i64) -> laravel::Result<Vec<String>> {
    println!("\nmerging loser {loser_id} into survivor {survivor_id}");
    let mut before = BTreeMap::new();
    for reference in references {
        before.insert(reference.key(), measure(reference, loser_id, survivor_id).await?);
    }
    let users_before = count("SELECT count(*) FROM users".into()).await?;
    let audits_before = count("SELECT count(*) FROM merge_audits".into()).await?;
    let markers_before = rsvp_markers(loser_id).await?;

    let mut survivor = User::find(survivor_id).await?.unwrap();
    let loser = User::find(loser_id).await?.unwrap();
    let npub = loser.nostr.clone().unwrap();
    let audit = merge::merge(&mut survivor, loser, &npub, "nostr_into_lightning", None).await?;

    assert_eq!(count("SELECT count(*) FROM users".into()).await?, users_before - 1);
    assert_eq!(
        count("SELECT count(*) FROM merge_audits".into()).await?,
        audits_before + 1
    );
    assert_eq!(
        rsvp_markers(loser_id).await?,
        0,
        "no RSVP marker names the loser ({markers_before} before)"
    );
    let moved: BTreeMap<&String, &serde_json::Value> = audit
        .moved_counts
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, n)| n.as_u64() != Some(0))
        .collect();
    println!("rsvp markers of the loser: {markers_before} -> 0, non-zero moved_counts: {moved:?}");

    let mut failures = Vec::new();
    for reference in references {
        let key = reference.key();
        let (b, a) = (before[&key], measure(reference, loser_id, survivor_id).await?);
        if b.loser != 0 || a != b {
            println!(
                "  {key:<46} {:<6} loser {}->{} survivor {}->{} rows {}->{} dangling {}->{}",
                reference.kind, b.loser, a.loser, b.survivor, a.survivor, b.total, a.total, b.dangling, a.dangling
            );
        }
        let mut check = |ok: bool, what: &str| {
            if !ok {
                failures.push(format!(
                    "{loser_id}->{survivor_id} {key}: {what} (before {b:?}, after {a:?})"
                ));
            }
        };
        if reference.leftover() {
            check(
                a.loser == b.loser && a.survivor == b.survivor && a.total == b.total,
                "a leftover is untouched",
            );
            check(
                a.dangling == b.dangling + b.loser,
                "only the loser's rows start dangling",
            );
            continue;
        }
        check(a.loser == 0, "nothing points at the loser");
        check(a.dangling == b.dangling, "no reference starts dangling");
        if DISCARDED.contains(&key.as_str()) {
            check(
                a.survivor == b.survivor && a.total == b.total - b.loser,
                "the loser's rows are deleted",
            );
        } else if DEDUPED.contains(&key.as_str()) {
            let collapsed = b.survivor + b.loser - a.survivor;
            check(
                a.survivor >= b.survivor && collapsed >= 0,
                "the survivor keeps its rows",
            );
            check(a.total == b.total - collapsed, "rows are only lost to the dedupe");
        } else {
            check(
                a.survivor == b.survivor + b.loser && a.total == b.total,
                "every row moves",
            );
        }
    }

    Ok(failures)
}
