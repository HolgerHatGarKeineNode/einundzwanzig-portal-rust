//! `nostr:ingest-rsvps`, hybrid RSVP (D12): reads the kind 31925 answers to the portal's own
//! kind 31923 events back from the configured relays and stores the newest valid one per key and
//! event.
//!
//! One run:
//!
//! 1. Scope: every meetup event that is published, not cancelled, at most
//!    [`PAST_GRACE_HOURS`] past its start, and whose meetup has `rsvp_enabled` and
//!    `attendees_public`. Nothing in scope opens no socket.
//! 2. Per relay one read: kind 31925 by `#a` in chunks of [`COORDINATES_PER_FILTER`], and kind 5
//!    by a block of the keys already stored, since a NIP-09 deletion carries neither the calendar
//!    coordinate nor the publisher key. Only keys never stored before cost a second read for
//!    their deletions.
//! 3. A relay that did not end every read with its EOSE is unknown: none of its events count and
//!    its cursor stays. An unknown relay is never read as "no RSVPs".
//! 4. The events of the complete relays are folded ([`crate::nostr::rsvp`]) against the stored
//!    rows and written in one transaction; every stored row is then re-linked to the account whose
//!    `users.nostr` is its npub.
//! 5. Each complete relay's cursor moves to the start of the run, unless the run ran out of
//!    signature checks or wall clock.
//!
//! Incremental reads ask for `since` = last complete run − 1 h; the full pass without `since`
//! runs per relay hourly, on the first run and with `--full`. This command writes
//! `meetup_event_nostr_rsvps` and nothing else, never the attendee JSON.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use laravel::cache;
use laravel::console::{Console, command};
use laravel::db::{self, Values, col};
use laravel::model::create;
use laravel::prelude::*;
use nostr::event::{Event, Kind};
use nostr::filter::{Filter, SingleLetterTag};
use nostr::key::PublicKey;
use nostr::types::Timestamp as NostrTimestamp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{FAILURE, SUCCESS};
use crate::config::services::NostrConfig;
use crate::models::{Meetup, MeetupEvent, MeetupEventNostrRsvp};
use crate::nostr::event::parse_keys;
use crate::nostr::rsvp::{self, DEFAULT_MAX_VERIFICATIONS, KIND_DELETION, KIND_RSVP, Stored, Target};
use crate::nostr::{calendar, outbox, relay};
use crate::php;

const COORDINATES_PER_FILTER: usize = 20;
const AUTHORS_PER_FILTER: usize = 100;
const FILTER_LIMIT: usize = 500;

/// Stored keys whose deletions one run asks for, swept block by block across runs, so a table an
/// attacker filled costs a fixed number of filters per run.
const DELETION_AUTHORS_PER_RUN: usize = 500;

/// Unlinked RSVPs stored per meetup event; an answer of a key linked to an account is never refused.
const MAX_UNLINKED_RSVPS_PER_EVENT: i64 = 200;

/// Wall clock one run may take, inside the ten-minute overlap lock: a run outliving its lock could
/// fold against the same snapshot as the next and put an older answer back.
const MAX_RUN_SECONDS: i64 = 240;

const CURSOR_OVERLAP_SECONDS: i64 = 3600;
const FULL_PASS_INTERVAL_SECONDS: i64 = 3600;

/// Late answers and relay lag still count for a day after the start; then the counts freeze.
const PAST_GRACE_HOURS: i64 = 24;

/// The primary-key lookups of one query.
const IDS_PER_QUERY: usize = 500;

const CURSOR_CACHE_PREFIX: &str = "nostr:ingest-rsvps:cursor:";

/// The PHP app keeps the cursor forever; the cache here needs a lifetime, so ten years.
const CURSOR_LIFETIME_DAYS: i64 = 3650;

/// The silence a subscription may keep, reset by every frame; the PHP `NostrRelayReader::TIMEOUT_SECONDS`.
const READ_TIMEOUT: Duration = Duration::from_secs(15);

/// Read NIP-52 RSVPs (kind 31925) to the portal's published meetup events from the configured relays and store them for counting.
#[command("nostr:ingest-rsvps")]
async fn ingest(
    /// Ignore the cursors and read every RSVP of the events in scope.
    #[arg(long)]
    full: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let config = laravel::config().section::<NostrConfig>().clone();
    let Some(keys) = config
        .publisher_key
        .as_deref()
        .filter(|key| !key.is_empty())
        .and_then(parse_keys)
    else {
        console.error("NOSTR_PUBLISHER_NSEC ist nicht gesetzt oder ungültig.");
        return Ok(FAILURE);
    };
    let publishers = vec![keys.public_key().to_hex()];
    if config.relays().is_empty() {
        console.error("No relays configured (NOSTR_RELAYS).");
        return Ok(FAILURE);
    }

    let run_started_at = unix_now();
    let deadline = run_started_at + MAX_RUN_SECONDS;
    let scope = events_in_scope(&publishers).await?;
    if scope.is_empty() {
        console.info("No published upcoming meetup event accepts Nostr RSVPs.");
        return Ok(SUCCESS);
    }
    // An RSVP that p-tags the portal goes to its inbox (NIP-65); one without that tag, and every
    // withdrawal, stays in the responder's outbox, which the configured relays stand in for.
    let inbox = outbox::read_relays(&keys.public_key(), &config, config.relays()).await;
    let relays = relay::normalise_list(&[inbox, config.relays()].concat());
    let scope_ids: Vec<i64> = scope.iter().map(|(id, _)| *id).collect();
    let scope_coordinates: Vec<String> = scope.into_iter().map(|(_, coordinate)| coordinate).collect();

    let mut events: Vec<Event> = Vec::new();
    let mut complete: Vec<(String, bool, usize)> = Vec::new();
    let mut unknown: Vec<(String, String)> = Vec::new();
    let mut out_of_time = false;
    for relay_url in &relays {
        let cursor = cursor(relay_url).await?;
        if unix_now() >= deadline {
            out_of_time = true;
            unknown.push((
                relay_url.clone(),
                format!("run budget of {MAX_RUN_SECONDS} s spent before this relay was read"),
            ));
            continue;
        }

        let last_ok = cursor.get("last_ok").filter(|value| !value.is_null());
        let full_pass = full
            || last_ok.is_none()
            || run_started_at - cursor.get("last_full").map_or(0, php::cast::int_ignoring_floats)
                >= FULL_PASS_INTERVAL_SECONDS;
        let since = match full_pass {
            true => None,
            false => Some((last_ok.map_or(0, php::cast::int_ignoring_floats) - CURSOR_OVERLAP_SECONDS).max(1)),
        };
        let deletion_offset = cursor.get("deletion_offset").map_or(0, php::cast::int_ignoring_floats);
        let (stored_pubkeys, next_deletion_offset) = deletion_author_block(&scope_ids, deletion_offset).await?;

        let mut filters = rsvp_filters(&scope_coordinates, since);
        filters.extend(deletion_filters(&stored_pubkeys, since));
        let read = relay::read_unverified(relay_url, &filters, READ_TIMEOUT).await;
        if let Some(failure) = read.failure {
            unknown.push((relay_url.clone(), failure));
            continue;
        }
        warn_if_truncated(relay_url, &read.events, &scope_coordinates, console);

        // A key seen for the first time may already have withdrawn its RSVP, and that deletion
        // was not asked for above.
        let mut new_authors: Vec<String> = Vec::new();
        for event in read.events.iter().filter(|event| event.kind.as_u16() == KIND_RSVP) {
            let pubkey = event.pubkey.to_hex();
            if !stored_pubkeys.contains(&pubkey) && !new_authors.contains(&pubkey) {
                new_authors.push(pubkey);
            }
        }
        if !new_authors.is_empty() {
            let deletions =
                relay::read_unverified(relay_url, &deletion_filters(&new_authors, since), READ_TIMEOUT).await;
            if let Some(failure) = deletions.failure {
                unknown.push((relay_url.clone(), failure));
                continue;
            }
            events.extend(deletions.events);
        }

        events.extend(read.events);
        complete.push((relay_url.clone(), full_pass, next_deletion_offset));
    }

    for (relay_url, failure) in &unknown {
        tracing::warn!(
            relay = relay_url,
            failure,
            "nostr:ingest-rsvps: relay answer unknown, its events and cursor are left untouched"
        );
        console.warn(format!(
            "{relay_url}: unknown ({failure}) — not counted, cursor not advanced"
        ));
    }
    if complete.is_empty() {
        console.error("No relay answered completely; nothing was changed.");
        return Ok(FAILURE);
    }

    let targets = targets_for(&rsvp::referenced_coordinates(&events, &publishers), &publishers).await?;
    let mut stored_ids: Vec<i64> = targets.values().map(|target| target.meetup_event_id).collect();
    stored_ids.extend(&scope_ids);
    stored_ids.sort_unstable();
    stored_ids.dedup();
    let stored = stored_rows(&stored_ids).await?;

    let folded = rsvp::fold(
        &events,
        &publishers,
        &targets,
        &stored,
        run_started_at,
        |event| event.verify().is_ok(),
        DEFAULT_MAX_VERIFICATIONS,
    );
    let refused = apply(&folded).await?;
    let relinked = relink_users().await?;

    // A run short of signature checks or wall clock has not seen everything the relays offered;
    // moving a cursor now would skip those events for good.
    let incomplete = folded.budget_exhausted || out_of_time || unix_now() >= deadline;
    if !incomplete {
        for (relay_url, full_pass, deletion_offset) in &complete {
            let last_full = match full_pass {
                true => json!(run_started_at),
                false => cursor(relay_url)
                    .await?
                    .get("last_full")
                    .cloned()
                    .unwrap_or(Value::Null),
            };
            let state = json!({
                "last_ok": run_started_at,
                "last_full": last_full,
                "deletion_offset": deletion_offset,
            });
            cache::put(&cursor_key(relay_url), state, CURSOR_LIFETIME_DAYS.days()).await?;
        }
    }

    let names = |relays: Vec<&String>| json!(relays).to_string();
    tracing::info!(
        relays_complete = %names(complete.iter().map(|(relay_url, ..)| relay_url).collect()),
        relays_unknown = %names(unknown.iter().map(|(relay_url, _)| relay_url).collect()),
        events_read = events.len(),
        verifications = folded.verifications,
        incomplete,
        upserts = folded.upserts.len(),
        deletions = folded.deletions.len(),
        refused_over_cap = refused,
        relinked,
        dropped = %json!(folded.dropped),
        "nostr:ingest-rsvps finished"
    );
    console.info(format!(
        "Relays complete: {}, unknown: {}. Events read: {}. Stored: {}, removed: {}, relinked: {relinked}.",
        complete.len(),
        unknown.len(),
        events.len(),
        folded.upserts.len(),
        folded.deletions.len(),
    ));
    for (reason, count) in &folded.dropped {
        console.line(format!("Dropped {count} × {reason}"));
    }
    if incomplete {
        console.error("Run incomplete (budget spent) — no cursor was advanced.");
        return Ok(FAILURE);
    }

    Ok(SUCCESS)
}

fn unix_now() -> i64 {
    laravel::now().timestamp().as_second()
}

/// The cursor of a relay; none yet, or an unreadable one, reads as empty and costs a full pass.
async fn cursor(relay_url: &str) -> laravel::Result<serde_json::Map<String, Value>> {
    let cursor: Option<Value> = cache::get(&cursor_key(relay_url)).await?;

    Ok(match cursor {
        Some(Value::Object(cursor)) => cursor,
        _ => serde_json::Map::new(),
    })
}

// The PHP app hashes with sha1; sha256 is the digest this app already has, and the cache entries
// are not shared with the PHP app.
fn cursor_key(relay_url: &str) -> String {
    format!(
        "{CURSOR_CACHE_PREFIX}{}",
        hex::encode(Sha256::digest(relay_url.as_bytes()))
    )
}

fn grace_start() -> laravel::time::Timestamp {
    (laravel::now() - PAST_GRACE_HOURS.hours()).timestamp()
}

/// The id and published coordinate of each event whose RSVPs are collected, by id. A stored
/// coordinate counts only when it is exactly the one the configured key publishes under, so a row
/// carrying another key's address cannot pull that key's RSVPs in.
async fn events_in_scope(publishers: &[String]) -> laravel::Result<Vec<(i64, String)>> {
    let events = MeetupEvent::query()
        .filter(
            MeetupEvent::nostr_coordinate.is_not_null()
                & MeetupEvent::cancelled_at.is_null()
                & MeetupEvent::start.ge(grace_start())
                & MeetupEvent::meetup.exists_where(Meetup::rsvp_enabled.eq(true) & Meetup::attendees_public.eq(true)),
        )
        .order_by(MeetupEvent::id)
        .get()
        .await?;

    Ok(events
        .into_iter()
        .filter_map(|event| {
            let coordinate = event.nostr_coordinate?;
            is_expected(&coordinate, event.id, publishers).then_some((event.id, coordinate))
        })
        .collect())
}

fn is_expected(coordinate: &str, event_id: i64, publishers: &[String]) -> bool {
    publishers
        .iter()
        .any(|pubkey| calendar::event_coordinate(pubkey, event_id) == coordinate)
}

/// The block of stored keys whose deletions this run asks for, and the offset the next run starts at.
async fn deletion_author_block(meetup_event_ids: &[i64], offset: i64) -> laravel::Result<(Vec<String>, usize)> {
    let pubkeys: Vec<String> = db::table("meetup_event_nostr_rsvps")
        .select(["pubkey"])
        .filter(col("meetup_event_id").is_in(meetup_event_ids))
        .distinct()
        .order_by("pubkey")
        .get::<(String,)>()
        .await?
        .into_iter()
        .map(|(pubkey,)| pubkey)
        .collect();
    if pubkeys.is_empty() {
        return Ok((Vec::new(), 0));
    }
    // PHP's `%` keeps the sign of the dividend, and a negative SQL offset is clamped to none.
    let total = pubkeys.len();
    let offset = usize::try_from(offset % i64::try_from(total).unwrap_or(i64::MAX)).unwrap_or(0);
    let block = pubkeys
        .into_iter()
        .skip(offset)
        .take(DELETION_AUTHORS_PER_RUN)
        .collect();

    Ok((block, (offset + DELETION_AUTHORS_PER_RUN) % total))
}

fn rsvp_filters(coordinates: &[String], since: Option<i64>) -> Vec<Filter> {
    coordinates
        .chunks(COORDINATES_PER_FILTER)
        .map(|chunk| {
            let filter = Filter::new()
                .kind(Kind::from(KIND_RSVP))
                .custom_tags(SingleLetterTag::LOWERCASE_A, chunk.iter().cloned());
            bounded(filter, since)
        })
        .collect()
}

fn deletion_filters(authors: &[String], since: Option<i64>) -> Vec<Filter> {
    authors
        .chunks(AUTHORS_PER_FILTER)
        .filter_map(|chunk| {
            let authors: Vec<PublicKey> = chunk
                .iter()
                .filter_map(|pubkey| PublicKey::from_hex(pubkey).ok())
                .collect();
            // A key that is no curve point signs nothing; an empty `authors` would ask for everyone's.
            (!authors.is_empty())
                .then(|| bounded(Filter::new().kind(Kind::from(KIND_DELETION)).authors(authors), since))
        })
        .collect()
}

fn bounded(filter: Filter, since: Option<i64>) -> Filter {
    let filter = match since {
        Some(since) => filter.since(NostrTimestamp::from_secs(u64::try_from(since).unwrap_or(1))),
        None => filter,
    };

    filter.limit(FILTER_LIMIT)
}

/// A filter that returned `limit` events may have been cut short by the relay; the run counts what
/// it got, but the missing tail is only recovered by a full pass.
fn warn_if_truncated(relay_url: &str, events: &[Event], coordinates: &[String], console: &mut Console) {
    let mut per_coordinate: HashMap<&str, usize> = HashMap::new();
    for event in events {
        for tag in event.tags.iter() {
            if let [name, value, ..] = tag.as_slice()
                && name == "a"
            {
                *per_coordinate.entry(value.as_str()).or_default() += 1;
            }
        }
    }

    for chunk in coordinates.chunks(COORDINATES_PER_FILTER) {
        let mut seen = HashSet::new();
        let count: usize = chunk
            .iter()
            .filter(|coordinate| seen.insert(coordinate.as_str()))
            .filter_map(|coordinate| per_coordinate.get(coordinate.as_str()))
            .sum();
        if count >= FILTER_LIMIT {
            tracing::warn!(
                relay = relay_url,
                events = count,
                "nostr:ingest-rsvps: a filter reached its limit, older RSVPs may be missing"
            );
            console.warn(format!(
                "{relay_url}: a filter returned {count} events (limit {FILTER_LIMIT})"
            ));
        }
    }
}

/// The meetup event behind each referenced coordinate, events outside the scope included, so an
/// RSVP to a cancelled or closed event is dropped with its real reason instead of as unknown.
///
/// The lookup runs over the primary key: the `d` tag of a portal event is `meetup-event-<id>`, so a
/// coordinate without one belongs to nobody here, and the stored coordinate is compared afterwards.
async fn targets_for(coordinates: &[String], publishers: &[String]) -> laravel::Result<HashMap<String, Target>> {
    let mut ids: Vec<i64> = coordinates
        .iter()
        .filter_map(|coordinate| {
            let d_tag = coordinate.splitn(3, ':').nth(2)?;
            let digits = d_tag.strip_prefix("meetup-event-")?;
            if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            // PHP's `(int)` saturates an overlong number.
            Some(digits.parse().unwrap_or(i64::MAX))
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();

    let window_start = grace_start();
    let mut targets = HashMap::new();
    for chunk in ids.chunks(IDS_PER_QUERY) {
        let events = MeetupEvent::query()
            .with(MeetupEvent::meetup)
            .filter(MeetupEvent::id.is_in(chunk.iter().copied()))
            .get()
            .await?;
        for event in events {
            let Some(coordinate) = event.nostr_coordinate.clone() else {
                continue;
            };
            if !is_expected(&coordinate, event.id, publishers) {
                continue;
            }
            targets.insert(
                coordinate,
                Target {
                    meetup_event_id: event.id,
                    cancelled: event.cancelled_at.is_some(),
                    rsvp_enabled: event.meetup.rsvp_enabled,
                    attendees_public: event.meetup.attendees_public,
                    in_window: event.start >= window_start,
                },
            );
        }
    }

    Ok(targets)
}

async fn stored_rows(meetup_event_ids: &[i64]) -> laravel::Result<HashMap<String, Stored>> {
    let mut stored = HashMap::new();
    for chunk in meetup_event_ids.chunks(IDS_PER_QUERY) {
        let rows = MeetupEventNostrRsvp::query()
            .filter(MeetupEventNostrRsvp::meetup_event_id.is_in(chunk.iter().copied()))
            .get()
            .await?;
        for row in rows {
            stored.insert(
                rsvp::key(row.meetup_event_id, &row.pubkey),
                Stored {
                    nostr_event_id: row.nostr_event_id,
                    d_tag: row.d_tag,
                    rsvp_created_at: row.rsvp_created_at,
                },
            );
        }
    }

    Ok(stored)
}

/// Writes what the fold decided, refusing more unlinked answers per event than
/// [`MAX_UNLINKED_RSVPS_PER_EVENT`]. The link is resolved here, not left to the re-link, because it
/// decides whether a row falls under the cap. Returns how many rows were refused.
async fn apply(folded: &rsvp::Folded) -> laravel::Result<usize> {
    let user_ids = user_ids_for(folded.upserts.iter().map(|row| row.pubkey.as_str())).await?;
    let mut event_ids: Vec<i64> = folded.upserts.iter().map(|row| row.meetup_event_id).collect();
    event_ids.sort_unstable();
    event_ids.dedup();
    let mut unlinked: HashMap<i64, i64> = if event_ids.is_empty() {
        HashMap::new()
    } else {
        db::table("meetup_event_nostr_rsvps")
            .select((col("meetup_event_id"), col("*").count()))
            .filter(col("meetup_event_id").is_in(&event_ids) & col("user_id").is_null())
            .group_by(["meetup_event_id"])
            .get::<(i64, i64)>()
            .await?
            .into_iter()
            .collect()
    };

    db::transaction(async |_| {
        let mut refused: BTreeMap<i64, usize> = BTreeMap::new();
        for row in &folded.upserts {
            let user_id = user_ids.get(&row.pubkey).copied();
            let existing = MeetupEventNostrRsvp::query()
                .filter(
                    MeetupEventNostrRsvp::meetup_event_id.eq(row.meetup_event_id)
                        & MeetupEventNostrRsvp::pubkey.eq(&row.pubkey),
                )
                .first()
                .await?;
            let now = php::date::stored_now()?;
            match existing {
                Some(mut existing) => {
                    existing
                        .update()
                        .nostr_event_id(&row.nostr_event_id)
                        .d_tag(&row.d_tag)
                        .status(row.status)
                        .rsvp_created_at(row.rsvp_created_at)
                        .updated_at(Some(now))
                        .await?;
                }
                None => {
                    if user_id.is_none() {
                        let stored = unlinked.entry(row.meetup_event_id).or_default();
                        if *stored >= MAX_UNLINKED_RSVPS_PER_EVENT {
                            *refused.entry(row.meetup_event_id).or_default() += 1;
                            continue;
                        }
                        *stored += 1;
                    }
                    create!(MeetupEventNostrRsvp {
                        meetup_event_id: row.meetup_event_id,
                        pubkey: &row.pubkey,
                        nostr_event_id: &row.nostr_event_id,
                        d_tag: &row.d_tag,
                        status: row.status,
                        rsvp_created_at: row.rsvp_created_at,
                        user_id: user_id,
                        created_at: Some(now),
                        updated_at: Some(now),
                    })
                    .await?;
                }
            }
        }

        for (meetup_event_id, pubkey) in &folded.deletions {
            MeetupEventNostrRsvp::query()
                .filter(
                    MeetupEventNostrRsvp::meetup_event_id.eq(*meetup_event_id)
                        & MeetupEventNostrRsvp::pubkey.eq(pubkey),
                )
                .delete()
                .await?;
        }

        if !refused.is_empty() {
            // Once per run, not once per event: a flood is one fact.
            tracing::warn!(
                cap = MAX_UNLINKED_RSVPS_PER_EVENT,
                per_meetup_event = %json!(refused),
                "nostr:ingest-rsvps: refused unlinked RSVPs over the per-event cap"
            );
        }

        Ok(refused.values().sum())
    })
    .await
}

/// Points every stored RSVP at the account whose `users.nostr` is its npub, the exact match the
/// Nostr login uses. Written through the query builder so `updated_at`, when the portal stored the
/// answer, does not move.
async fn relink_users() -> laravel::Result<u64> {
    let links: Vec<(String, Option<i64>)> = db::table("meetup_event_nostr_rsvps")
        .select(["pubkey", "user_id"])
        .distinct()
        .get()
        .await?;
    let mut by_pubkey: BTreeMap<&str, Vec<Option<i64>>> = BTreeMap::new();
    for (pubkey, user_id) in &links {
        by_pubkey.entry(pubkey.as_str()).or_default().push(*user_id);
    }
    let user_ids = user_ids_for(by_pubkey.keys().copied()).await?;

    let mut relinked = 0;
    for (pubkey, linked) in by_pubkey {
        let user_id = user_ids.get(pubkey).copied();
        if linked.iter().all(|linked| *linked == user_id) {
            continue;
        }
        relinked += db::table("meetup_event_nostr_rsvps")
            .filter(col("pubkey").eq(pubkey))
            .update(Values::new().set("user_id", user_id))
            .await?;
    }

    Ok(relinked)
}

/// Pubkey to account id; of several accounts carrying one npub the oldest wins.
async fn user_ids_for<'a>(pubkeys: impl Iterator<Item = &'a str>) -> laravel::Result<HashMap<String, i64>> {
    let mut npubs: HashMap<String, String> = HashMap::new();
    for pubkey in pubkeys {
        if let Some(npub) = crate::login::nostr::npub(pubkey) {
            npubs.insert(pubkey.to_owned(), npub);
        }
    }
    let wanted: Vec<String> = npubs.values().cloned().collect::<HashSet<_>>().into_iter().collect();

    let mut user_by_npub: HashMap<String, i64> = HashMap::new();
    for chunk in wanted.chunks(IDS_PER_QUERY) {
        let users: Vec<(i64, String)> = db::table("users")
            .select(["id", "nostr"])
            .filter(col("nostr").is_in(chunk))
            .order_by("id")
            .get()
            .await?;
        for (id, npub) in users {
            user_by_npub.entry(npub).or_insert(id);
        }
    }

    Ok(npubs
        .into_iter()
        .filter_map(|(pubkey, npub)| user_by_npub.get(&npub).map(|id| (pubkey, *id)))
        .collect())
}
