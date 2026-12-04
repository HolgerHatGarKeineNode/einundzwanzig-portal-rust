//! `NostrRsvpFold`: validates the kind 31925 RSVPs and kind 5 deletions read from relays and folds
//! them into the one stored answer per meetup event and key. Pure: no database, clock or network.
//!
//! The order of the rules is a security property. Everything decidable from the tags is decided
//! first and only what survives is verified, at most [`DEFAULT_MAX_VERIFICATIONS`] times per run,
//! so an event that fails a cheap rule never costs a signature check:
//!
//! 1. An RSVP whose id is already stored is skipped; variants sharing an id are tried in turn and
//!    the one that verifies wins, never the first arrival.
//! 2. `created_at` is at most [`MAX_CLOCK_SKEW_SECONDS`] in the future.
//! 3. An RSVP carries exactly one `a` tag, exactly `31923:<publisher>:<d>`.
//! 4. That coordinate belongs to a published, current, not cancelled event whose meetup accepts
//!    RSVPs and shows its attendees.
//! 5. `status` is one of `accepted`, `tentative`, `declined`.
//! 6. A deletion counts only from a key with a stored RSVP or a candidate in this batch.
//! 7. Only now are id and signature checked.
//! 8. A NIP-09 deletion withdraws only its own key's RSVPs: by `e` = id, or by
//!    `a` = `31925:<same key>:<d>` for every version up to the deletion's `created_at`.
//! 9. Per event and key the newest `created_at` wins, on a tie the lowest id (NIP-01's rule for
//!    replaceable events); a stored row takes part, so a late older RSVP never overwrites it.

use std::collections::{BTreeMap, HashMap, HashSet};

use nostr::event::Event;

use crate::models::NostrRsvpStatus;

pub const KIND_RSVP: u16 = 31925;
pub const KIND_DELETION: u16 = 5;
pub const KIND_TIME_BASED_EVENT: u16 = 31923;
pub const MAX_CLOCK_SKEW_SECONDS: i64 = 900;
pub const MAX_D_TAG_LENGTH: usize = 255;

/// Signature checks one run may spend: about 47 s of CPU at the PHP app's measured 47 ms each. A run
/// that hits it is incomplete, and the command moves no cursor.
pub const DEFAULT_MAX_VERIFICATIONS: usize = 1000;

/// Why an event was thrown away, as the run's log counts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Drop {
    InvalidSignature,
    FutureCreatedAt,
    UnexpectedKind,
    MissingCoordinate,
    AmbiguousCoordinate,
    ForeignCoordinate,
    UnknownEvent,
    EventCancelled,
    EventOutOfWindow,
    RsvpDisabled,
    AttendeesNotPublic,
    InvalidStatus,
    InvalidDTag,
    Deleted,
    IrrelevantDeletion,
    VerificationBudget,
}

impl Drop {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSignature => "invalid_signature",
            Self::FutureCreatedAt => "future_created_at",
            Self::UnexpectedKind => "unexpected_kind",
            Self::MissingCoordinate => "missing_coordinate",
            Self::AmbiguousCoordinate => "ambiguous_coordinate",
            Self::ForeignCoordinate => "foreign_coordinate",
            Self::UnknownEvent => "unknown_event",
            Self::EventCancelled => "event_cancelled",
            Self::EventOutOfWindow => "event_out_of_window",
            Self::RsvpDisabled => "rsvp_disabled",
            Self::AttendeesNotPublic => "attendees_not_public",
            Self::InvalidStatus => "invalid_status",
            Self::InvalidDTag => "invalid_d_tag",
            Self::Deleted => "deleted",
            Self::IrrelevantDeletion => "irrelevant_deletion",
            Self::VerificationBudget => "verification_budget",
        }
    }
}

/// The meetup event behind a published coordinate, `NostrRsvpTarget`.
#[derive(Clone, Debug)]
pub struct Target {
    pub meetup_event_id: i64,
    pub cancelled: bool,
    pub rsvp_enabled: bool,
    pub attendees_public: bool,
    pub in_window: bool,
}

/// What is stored for one event and key, as far as the fold compares it.
#[derive(Clone, Debug)]
pub struct Stored {
    pub nostr_event_id: String,
    pub d_tag: String,
    pub rsvp_created_at: i64,
}

/// A verified RSVP as it is stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rsvp {
    pub meetup_event_id: i64,
    pub pubkey: String,
    pub nostr_event_id: String,
    pub d_tag: String,
    pub status: NostrRsvpStatus,
    pub rsvp_created_at: i64,
}

/// `NostrRsvpFoldResult`.
#[derive(Debug, Default)]
pub struct Folded {
    /// The rows to write, ordered by `<meetup event>:<pubkey>` as text.
    pub upserts: Vec<Rsvp>,
    /// The stored rows a deletion withdrew: meetup event and pubkey.
    pub deletions: Vec<(i64, String)>,
    pub dropped: BTreeMap<&'static str, usize>,
    /// Signature checks spent.
    pub verifications: usize,
    /// Events were left unverified: the run is incomplete and no cursor may move.
    pub budget_exhausted: bool,
}

impl Folded {
    fn drop(&mut self, reason: Drop) {
        *self.dropped.entry(reason.as_str()).or_default() += 1;
    }
}

/// The key the stored rows and the winners go by, `"<meetup event>:<pubkey>"`.
pub fn key(meetup_event_id: i64, pubkey: &str) -> String {
    format!("{meetup_event_id}:{pubkey}")
}

/// The `a` values of the RSVPs that point at a publisher's kind 31923, in first-seen order: the
/// only coordinates worth resolving to a meetup event.
pub fn referenced_coordinates(events: &[Event], publishers: &[String]) -> Vec<String> {
    let mut coordinates: Vec<String> = Vec::new();
    for event in events.iter().filter(|event| event.kind.as_u16() == KIND_RSVP) {
        for value in tag_values(event, "a") {
            if is_publisher_coordinate(value, publishers) && !coordinates.iter().any(|known| known == value) {
                coordinates.push(value.to_owned());
            }
        }
    }

    coordinates
}

/// Fold the events of every relay that answered completely against the stored rows. `verify` is
/// the id and signature check, injectable so a test can count its calls.
pub fn fold(
    events: &[Event],
    publishers: &[String],
    targets: &HashMap<String, Target>,
    stored: &HashMap<String, Stored>,
    now: i64,
    mut verify: impl FnMut(&Event) -> bool,
    max_verifications: usize,
) -> Folded {
    let mut folded = Folded::default();

    // A stored winner comes back on every read; checking it again would change nothing.
    let stored_ids: HashSet<&str> = stored.values().map(|row| row.nostr_event_id.as_str()).collect();
    let stored_pubkeys: HashSet<&str> = stored
        .keys()
        .filter_map(|key| key.split_once(':').map(|(_, pubkey)| pubkey))
        .collect();

    let mut rsvps_by_id: Vec<Vec<(&Event, Rsvp)>> = Vec::new();
    let mut candidate_pubkeys: HashSet<String> = HashSet::new();
    let mut deletion_events: Vec<&Event> = Vec::new();
    for variants in by_id(events) {
        let mut candidates = Vec::new();
        for event in variants {
            let kind = event.kind.as_u16();
            let id = event.id.to_hex();
            if kind == KIND_RSVP && stored_ids.contains(id.as_str()) {
                continue;
            }
            if i64::try_from(event.created_at.as_secs()).map_or(true, |at| at > now + MAX_CLOCK_SKEW_SECONDS) {
                folded.drop(Drop::FutureCreatedAt);
                continue;
            }
            if kind == KIND_DELETION {
                deletion_events.push(event);
                continue;
            }
            if kind != KIND_RSVP {
                folded.drop(Drop::UnexpectedKind);
                continue;
            }
            match validate_rsvp(event, publishers, targets) {
                Ok(candidate) => {
                    candidate_pubkeys.insert(candidate.pubkey.clone());
                    candidates.push((event, candidate));
                }
                Err(reason) => folded.drop(reason),
            }
        }
        if !candidates.is_empty() {
            rsvps_by_id.push(candidates);
        }
    }

    // A kind 5 of a key the portal holds no RSVP of, and that sent none now, removes nothing.
    let mut relevant_deletions = Vec::new();
    for event in deletion_events {
        let author = event.pubkey.to_hex();
        if stored_pubkeys.contains(author.as_str()) || candidate_pubkeys.contains(&author) {
            relevant_deletions.push(event);
        } else {
            folded.drop(Drop::IrrelevantDeletion);
        }
    }

    let mut spend = |folded: &mut Folded, event: &Event| -> Option<bool> {
        if folded.verifications >= max_verifications {
            folded.budget_exhausted = true;
            folded.drop(Drop::VerificationBudget);
            return None;
        }
        folded.verifications += 1;
        Some(verify(event))
    };

    let mut deleted_ids: HashMap<String, HashSet<String>> = HashMap::new();
    let mut deleted_addresses: HashMap<String, HashMap<String, i64>> = HashMap::new();
    // Deletions first: they take counts away, so a squeezed run must not skip them.
    for event in relevant_deletions {
        match spend(&mut folded, event) {
            None => break,
            Some(false) => folded.drop(Drop::InvalidSignature),
            Some(true) => collect_deletion(event, &mut deleted_ids, &mut deleted_addresses),
        }
    }
    let is_deleted = |pubkey: &str, id: &str, d_tag: &str, created_at: i64| {
        deleted_ids.get(pubkey).is_some_and(|ids| ids.contains(id))
            || deleted_addresses
                .get(pubkey)
                .and_then(|addresses| addresses.get(d_tag))
                .is_some_and(|deleted_at| created_at <= *deleted_at)
    };

    let mut winners: BTreeMap<String, Rsvp> = BTreeMap::new();
    'ids: for variants in rsvps_by_id {
        for (event, candidate) in variants {
            match spend(&mut folded, event) {
                None => break 'ids,
                Some(false) => {
                    folded.drop(Drop::InvalidSignature);
                    continue;
                }
                Some(true) => {}
            }
            if is_deleted(
                &candidate.pubkey,
                &candidate.nostr_event_id,
                &candidate.d_tag,
                candidate.rsvp_created_at,
            ) {
                folded.drop(Drop::Deleted);
                break;
            }
            let key = key(candidate.meetup_event_id, &candidate.pubkey);
            if winners.get(&key).is_none_or(|current| {
                is_newer(
                    (candidate.rsvp_created_at, &candidate.nostr_event_id),
                    (current.rsvp_created_at, &current.nostr_event_id),
                )
            }) {
                winners.insert(key, candidate);
            }
            // An id binds its content, so at most one variant of it verifies.
            break;
        }
    }

    for (key, row) in stored {
        let Some((meetup_event_id, pubkey)) = key.split_once(':') else {
            continue;
        };
        let stored_is_deleted = is_deleted(pubkey, &row.nostr_event_id, &row.d_tag, row.rsvp_created_at);
        if let Some(winner) = winners.get(key) {
            if !stored_is_deleted
                && !is_newer(
                    (winner.rsvp_created_at, &winner.nostr_event_id),
                    (row.rsvp_created_at, &row.nostr_event_id),
                )
            {
                winners.remove(key);
            }
            continue;
        }
        if stored_is_deleted && let Ok(meetup_event_id) = meetup_event_id.parse() {
            folded.deletions.push((meetup_event_id, pubkey.to_owned()));
        }
    }
    folded.upserts = winners.into_values().collect();

    folded
}

/// The candidate row of a kind 31925, or why it is dropped.
fn validate_rsvp(event: &Event, publishers: &[String], targets: &HashMap<String, Target>) -> Result<Rsvp, Drop> {
    let coordinates = tag_values(event, "a");
    let coordinate = match coordinates.as_slice() {
        [] => return Err(Drop::MissingCoordinate),
        [coordinate] => *coordinate,
        _ => return Err(Drop::AmbiguousCoordinate),
    };
    if !is_publisher_coordinate(coordinate, publishers) {
        return Err(Drop::ForeignCoordinate);
    }
    let target = match targets.get(coordinate) {
        None => return Err(Drop::UnknownEvent),
        Some(target) if target.cancelled => return Err(Drop::EventCancelled),
        Some(target) if !target.in_window => return Err(Drop::EventOutOfWindow),
        Some(target) if !target.rsvp_enabled => return Err(Drop::RsvpDisabled),
        Some(target) if !target.attendees_public => return Err(Drop::AttendeesNotPublic),
        Some(target) => target,
    };
    let mut statuses = tag_values(event, "status");
    statuses.sort_unstable();
    statuses.dedup();
    let status = match statuses.as_slice() {
        [status] => NostrRsvpStatus::from_tag(status).ok_or(Drop::InvalidStatus)?,
        _ => return Err(Drop::InvalidStatus),
    };
    // NIP-01: an addressable event without a `d` tag has the empty string as its `d`.
    let d_tag = tag_values(event, "d").first().copied().unwrap_or_default();
    if d_tag.chars().count() > MAX_D_TAG_LENGTH {
        return Err(Drop::InvalidDTag);
    }

    Ok(Rsvp {
        meetup_event_id: target.meetup_event_id,
        pubkey: event.pubkey.to_hex(),
        nostr_event_id: event.id.to_hex(),
        d_tag: d_tag.to_owned(),
        status,
        rsvp_created_at: i64::try_from(event.created_at.as_secs()).unwrap_or(i64::MAX),
    })
}

/// What a verified kind 5 withdraws, only ever for its own key.
fn collect_deletion(
    event: &Event,
    deleted_ids: &mut HashMap<String, HashSet<String>>,
    deleted_addresses: &mut HashMap<String, HashMap<String, i64>>,
) {
    let pubkey = event.pubkey.to_hex();
    let created_at = i64::try_from(event.created_at.as_secs()).unwrap_or(i64::MAX);
    for id in tag_values(event, "e") {
        deleted_ids.entry(pubkey.clone()).or_default().insert(id.to_owned());
    }
    for address in tag_values(event, "a") {
        let parts: Vec<&str> = address.splitn(3, ':').collect();
        if let [kind, author, d_tag] = parts.as_slice()
            && *kind == KIND_RSVP.to_string()
            && *author == pubkey
        {
            let deleted_at = deleted_addresses
                .entry(pubkey.clone())
                .or_default()
                .entry((*d_tag).to_owned())
                .or_insert(0);
            *deleted_at = (*deleted_at).max(created_at);
        }
    }
}

fn is_publisher_coordinate(coordinate: &str, publishers: &[String]) -> bool {
    let parts: Vec<&str> = coordinate.splitn(3, ':').collect();

    matches!(parts.as_slice(), [kind, pubkey, d_tag]
        if *kind == KIND_TIME_BASED_EVENT.to_string()
            && publishers.iter().any(|publisher| publisher == pubkey)
            && !d_tag.is_empty())
}

/// Newer `created_at` wins; on a tie the lower id.
fn is_newer(candidate: (i64, &str), current: (i64, &str)) -> bool {
    if candidate.0 != current.0 {
        return candidate.0 > current.0;
    }

    candidate.1 < current.1
}

/// The values of the tags named `name` that have one.
fn tag_values<'a>(event: &'a Event, name: &str) -> Vec<&'a str> {
    event
        .tags
        .iter()
        .filter_map(|tag| match tag.as_slice() {
            [tag_name, value, ..] if tag_name == name => Some(value.as_str()),
            _ => None,
        })
        .collect()
}

/// The events grouped by id in first-seen order, without deciding yet which variant counts.
fn by_id(events: &[Event]) -> Vec<Vec<&Event>> {
    let mut groups: Vec<Vec<&Event>> = Vec::new();
    let mut index: HashMap<_, usize> = HashMap::new();
    for event in events {
        let group = *index.entry(event.id).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(event);
    }

    groups
}
