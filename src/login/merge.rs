//! `MergeUserAccounts`: moves everything a second account (the loser) owns onto the account that
//! survives it, then deletes the now empty loser. One transaction: any failing step rolls back
//! every move, and both accounts stay as they were.
//!
//! The caller decides the direction and has proven that both accounts belong to the same person.

use laravel::db::{self, Values, col};
use laravel::model::create;
use serde_json::{Map, Value};

use crate::models::{MergeAudit, User};

/// Tables carrying a plain `created_by` user FK with no per-user uniqueness.
const CREATED_BY_TABLES: [&str; 13] = [
    "cities",
    "lecturers",
    "courses",
    "course_events",
    "libraries",
    "podcasts",
    "episodes",
    "meetups",
    "library_items",
    "self_hosted_services",
    "votes",
    "project_proposals",
    "meetup_events",
];

/// Tables carrying a plain `user_id` FK with no per-user uniqueness. `orange_pills` is gone from
/// the schema; PHP's `Schema::hasTable` guard counted it as `0`, and so does this port.
const USER_ID_TABLES: [&str; 2] = ["project_proposals", "orange_pills"];

/// Per-user rows that are dropped with the loser.
const DISCARD_TABLES: [&str; 5] = [
    "sessions",
    "login_keys",
    "oauth_access_tokens",
    "oauth_auth_codes",
    "oauth_device_codes",
];

/// Foreign keys to `users` the PHP lists miss, moved here since the P5 port ("fixed early").
/// Deleting the loser took the RSVP times and webhook subscriptions with it (`ON DELETE
/// CASCADE`) and cleared the author of tags, API changes and Nostr RSVPs (`SET NULL`).
const ADDED_CREATED_BY_TABLES: [&str; 1] = ["tags"];
const ADDED_USER_ID_TABLES: [&str; 3] = ["webhook_subscriptions", "api_changes", "meetup_event_nostr_rsvps"];
/// Unique per event and user, so deduplicated like a pivot before the move.
const ADDED_PIVOT: (&str, &str) = ("meetup_event_rsvp_times", "meetup_event_id");

/// The loser's attributes that `attributesToArray()` leaves out of the audit snapshot.
const HIDDEN_FIELDS: [&str; 4] = [
    "password",
    "remember_token",
    "two_factor_recovery_codes",
    "two_factor_secret",
];

/// Encrypted at rest; the snapshot records only that a value was there.
const REDACTED_SNAPSHOT_FIELDS: [&str; 2] = ["public_key", "email"];

/// The `datetime` casts and timestamps that `attributesToArray()` serializes as ISO 8601.
const DATE_FIELDS: [&str; 5] = [
    "email_verified_at",
    "meetup_privacy_hint_dismissed_at",
    "lightning_retired_at",
    "created_at",
    "updated_at",
];

/// Timestamps without a cast, which stay the string PDO read.
const PLAIN_TIMESTAMP_FIELDS: [&str; 2] = ["two_factor_confirmed_at", "change_time"];

/// `MergeUserAccounts::handle`. `direction` is a label for the audit row, not branched on.
pub async fn merge(
    survivor: &mut User,
    loser: User,
    verified_identity: &str,
    direction: &str,
    actor_id: Option<i64>,
) -> laravel::Result<MergeAudit> {
    db::transaction(async |_| {
        let (from, to) = (loser.id, survivor.id);
        let public_key = loser.public_key_plaintext().await?;
        let snapshot = snapshot(from).await?;

        let mut counts = Map::new();
        let mut count = |key: String, moved: u64| {
            counts.insert(key, Value::from(moved));
        };

        count("meetup_user".into(), merge_meetup_memberships(from, to).await?);
        count(
            "user_badges".into(),
            repoint_pivot("user_badges", "badge_id", from, to).await?,
        );
        count(
            "library_item_user".into(),
            repoint_pivot("library_item_user", "library_item_id", from, to).await?,
        );
        count(
            "roles".into(),
            repoint_morph_pivot("model_has_roles", "role_id", from, to).await?,
        );
        count(
            "permissions".into(),
            repoint_morph_pivot("model_has_permissions", "permission_id", from, to).await?,
        );
        for table in CREATED_BY_TABLES {
            count(
                format!("created_by:{table}"),
                repoint_column(table, "created_by", from, to).await?,
            );
        }
        for table in USER_ID_TABLES {
            count(
                format!("user_id:{table}"),
                repoint_column(table, "user_id", from, to).await?,
            );
        }
        // Votes have no unique key, but a second vote on a proposal would count the person twice.
        count(
            "votes".into(),
            repoint_pivot("votes", "project_proposal_id", from, to).await?,
        );
        count("rsvp".into(), rewrite_rsvp_json(from, to).await?);

        for table in ADDED_CREATED_BY_TABLES {
            count(
                format!("created_by:{table}"),
                repoint_column(table, "created_by", from, to).await?,
            );
        }
        for table in ADDED_USER_ID_TABLES {
            count(
                format!("user_id:{table}"),
                repoint_column(table, "user_id", from, to).await?,
            );
        }
        let (table, key) = ADDED_PIVOT;
        count(table.into(), repoint_pivot(table, key, from, to).await?);

        for table in DISCARD_TABLES {
            if has_column(table, "user_id").await? {
                db::table(table).filter(col("user_id").eq(from)).delete().await?;
            }
        }
        db::table("personal_access_tokens")
            .filter(col("tokenable_type").eq(User::MORPH_TYPE) & col("tokenable_id").eq(from))
            .delete()
            .await?;

        let audit = create!(MergeAudit {
            survivor_id: to,
            loser_id: Some(from),
            direction: direction,
            verified_identity: verified_identity,
            loser_snapshot: Value::Object(snapshot),
            moved_counts: Value::Object(counts),
            actor_id: actor_id,
        })
        .await?;

        // Gone, with its blind indexes, before its identity lands on the survivor: both rows
        // holding the same key would collide on the blind index.
        let nostr = loser.nostr.clone();
        loser.delete().await?;

        if survivor.public_key.is_none()
            && let Some(key) = public_key
        {
            survivor.assign_public_key(&key).await?;
        }
        if survivor.nostr.is_none()
            && let Some(nostr) = nostr
        {
            laravel::model::update!(survivor { nostr: Some(nostr) }).await?;
        }

        Ok(audit)
    })
    .await
}

/// `attributesToArray()` of the loser: every column, hidden ones left out, encrypted ones
/// redacted, dates as Laravel serializes them.
async fn snapshot(user_id: i64) -> laravel::Result<Map<String, Value>> {
    let row = db::query!("SELECT row_to_json(users) FROM users WHERE id = {user_id}")
        .scalar::<Value>()
        .await?;
    let Some(Value::Object(mut attributes)) = row else {
        return Err(laravel::Error::msg(format!("user {user_id} has no row to snapshot")));
    };

    for field in HIDDEN_FIELDS {
        attributes.shift_remove(field);
    }
    for (field, value) in &mut attributes {
        let Value::String(text) = value else { continue };
        if REDACTED_SNAPSHOT_FIELDS.contains(&field.as_str()) {
            *value = Value::from("[redacted]");
        } else if DATE_FIELDS.contains(&field.as_str()) {
            *value = Value::from(format!("{text}.000000Z"));
        } else if PLAIN_TIMESTAMP_FIELDS.contains(&field.as_str()) {
            *value = Value::from(text.replacen('T', " ", 1));
        }
    }

    Ok(attributes)
}

/// Memberships move; where both accounts are members, a leadership of either survives.
async fn merge_meetup_memberships(from: i64, to: i64) -> laravel::Result<u64> {
    let survivor_meetups: Vec<i64> = db::table("meetup_user")
        .filter(col("user_id").eq(to))
        .pluck("meetup_id")
        .await?;
    let shared_leader_meetups: Vec<i64> = db::table("meetup_user")
        .filter(col("user_id").eq(from) & col("is_leader").eq(true) & col("meetup_id").is_in(&survivor_meetups))
        .pluck("meetup_id")
        .await?;
    if !shared_leader_meetups.is_empty() {
        db::table("meetup_user")
            .filter(col("user_id").eq(to) & col("meetup_id").is_in(&shared_leader_meetups))
            .update(Values::new().set("is_leader", true))
            .await?;
    }

    repoint_pivot("meetup_user", "meetup_id", from, to).await
}

/// A pivot unique on `user_id` and `key`: the loser's rows for a key the survivor holds are
/// dropped, the rest move. Returns the number moved.
async fn repoint_pivot(table: &str, key: &str, from: i64, to: i64) -> laravel::Result<u64> {
    let survivor_keys: Vec<i64> = db::table(table).filter(col("user_id").eq(to)).pluck(key).await?;
    db::table(table)
        .filter(col("user_id").eq(from) & col(key).is_in(&survivor_keys))
        .delete()
        .await?;

    db::table(table)
        .filter(col("user_id").eq(from))
        .update(Values::new().set("user_id", to))
        .await
}

/// spatie's `model_has_roles` and `model_has_permissions`, the same as [`repoint_pivot`] for the
/// user morph type.
async fn repoint_morph_pivot(table: &str, key: &str, from: i64, to: i64) -> laravel::Result<u64> {
    let of = |user_id: i64| col("model_type").eq(User::MORPH_TYPE) & col("model_id").eq(user_id);
    let survivor_keys: Vec<i64> = db::table(table).filter(of(to)).pluck(key).await?;
    db::table(table)
        .filter(of(from) & col(key).is_in(&survivor_keys))
        .delete()
        .await?;

    db::table(table)
        .filter(of(from))
        .update(Values::new().set("model_id", to))
        .await
}

async fn repoint_column(table: &str, column: &str, from: i64, to: i64) -> laravel::Result<u64> {
    if !has_column(table, column).await? {
        return Ok(0);
    }

    db::table(table)
        .filter(col(column).eq(from))
        .update(Values::new().set(column, to))
        .await
}

#[derive(db::FromRow)]
struct RsvpRow {
    id: i64,
    attendees: Option<Value>,
    might_attendees: Option<Value>,
}

/// The RSVP lists on `meetup_events` hold `"id_<user>|<name>"` strings. The loser's become the
/// survivor's, one entry per user. Returns the number of events rewritten.
async fn rewrite_rsvp_json(from: i64, to: i64) -> laravel::Result<u64> {
    let needle = format!("%id_{from}|%");
    // All rows first: paging over a filter on the column being rewritten would skip rows.
    let rows: Vec<RsvpRow> = db::table("meetup_events")
        .select(["id", "attendees", "might_attendees"])
        .filter(db::raw!(
            "(attendees::text LIKE {needle} OR might_attendees::text LIKE {needle})"
        ))
        .get()
        .await?;

    let mut touched = 0;
    for row in rows {
        let mut values = Values::new();
        let mut changed = false;
        for (column, list) in [("attendees", row.attendees), ("might_attendees", row.might_attendees)] {
            // `json_decode($value ?? '[]', true)`: SQL NULL is an empty list, a scalar is skipped.
            let entries = match list.unwrap_or(Value::Array(Vec::new())) {
                Value::Array(entries) => entries,
                Value::Object(entries) => entries.into_iter().map(|(_, entry)| entry).collect(),
                _ => continue,
            };
            values = values.set(column, Value::from(rewrite_rsvp_list(entries, from, to)));
            changed = true;
        }
        if changed {
            db::table("meetup_events")
                .filter(col("id").eq(row.id))
                .update(values)
                .await?;
            touched += 1;
        }
    }

    Ok(touched)
}

/// The loser's marker becomes the survivor's; the first entry per `id_<n>` stays. The key is the
/// id, not the whole string: the two accounts carry different names.
fn rewrite_rsvp_list(entries: Vec<Value>, from: i64, to: i64) -> Vec<String> {
    let loser_prefix = format!("id_{from}|");
    let mut seen = std::collections::HashSet::new();

    entries
        .into_iter()
        .filter_map(|entry| match entry {
            Value::String(entry) => Some(entry),
            _ => None,
        })
        .map(|entry| match entry.strip_prefix(&loser_prefix) {
            Some(name) => format!("id_{to}|{name}"),
            None => entry,
        })
        .filter(|entry| seen.insert(entry.split('|').next().unwrap_or_default().to_owned()))
        .collect()
}

/// `Schema::hasColumn`, which also answers PHP's `Schema::hasTable` guards.
pub(crate) async fn has_column(table: &str, column: &str) -> laravel::Result<bool> {
    Ok(db::query!(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns
            WHERE table_schema = current_schema() AND table_name = {table} AND column_name = {column})"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn rsvp_lists_keep_one_entry_per_user_and_drop_non_strings() {
        let entries = json!(["id_1|Alice", "id_2|Bob", 7, "id_3|Carol", "id_2|Bob again"]);
        let Value::Array(entries) = entries else { unreachable!() };

        assert_eq!(rewrite_rsvp_list(entries, 2, 1), ["id_1|Alice", "id_3|Carol"]);
    }

    #[test]
    fn a_loser_marker_is_rewritten_even_without_the_survivor() {
        let Value::Array(entries) = json!(["id_12|Bob", "id_2|Bob"]) else {
            unreachable!()
        };

        assert_eq!(rewrite_rsvp_list(entries, 2, 1), ["id_12|Bob", "id_1|Bob"]);
    }
}
