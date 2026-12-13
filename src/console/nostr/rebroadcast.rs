//! `nostr:rebroadcast-calendar`: reads which relays hold the current version of every upcoming
//! calendar event and calendar, and offers it to those that don't. A relay that never got an
//! event, or dropped it, otherwise keeps missing it until the payload changes.

use std::collections::HashMap;

use laravel::cache;
use laravel::console::{Console, command};
use laravel::prelude::*;
use laravel::time::Timestamp;
use nostr::event::{Event, Kind};
use nostr::filter::Filter;
use nostr::key::{Keys, PublicKey};
use nostr::types::Timestamp as NostrTimestamp;

use super::nip52::{Record, Sender, UNDECODABLE_KEY, now, remember};
use super::{FAILURE, SUCCESS, upcoming};
use crate::config::services::NostrConfig;
use crate::models::{City, Meetup, MeetupEvent};
use crate::nostr::event::{parse_keys, sign};
use crate::nostr::relay;
use crate::nostr::{Payload, calendar, outbox};
use crate::php;

/// The `d` tags asked for in one filter, and so the records checked per batch.
const D_TAGS_PER_FILTER: usize = 40;

const CURSOR_CACHE_PREFIX: &str = "nostr:rebroadcast-calendar:cursor:";

/// The PHP app keeps the cursor forever; the cache here needs a lifetime, so ten years.
const CURSOR_LIFETIME_DAYS: i64 = 3650;

/// The silence a subscription may keep, reset by every frame; the PHP `NostrRelayReader::TIMEOUT_SECONDS`.
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// Send upcoming calendar events to the relays that do not hold them (reads first; dry run without --force).
#[command("nostr:rebroadcast-calendar")]
#[allow(clippy::too_many_arguments)]
async fn rebroadcast(
    /// Meetup or MeetupEvent; omit to do both.
    #[arg(long)]
    model: Option<String>,
    /// Records checked per model and run; 0 means all.
    #[arg(long, default_value = "40")]
    limit: String,
    /// Events offered to one relay per run at most; 0 means no cap.
    #[arg(long = "per-relay", default_value = "8")]
    per_relay: String,
    /// Seconds between two sends.
    #[arg(long, default_value = "3")]
    sleep: String,
    /// Stop starting new work after this many seconds; 0 means no limit.
    #[arg(long = "max-seconds", default_value = "480")]
    max_seconds: String,
    /// Actually transmit. Without it: read the relays and print what is missing.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let config = laravel::config().section::<NostrConfig>().clone();
    let Some(secret) = php::truthy(config.publisher_key.as_deref()) else {
        console.error("NOSTR_PUBLISHER_NSEC is not set.");
        return Ok(FAILURE);
    };
    if let Some(model) = model.as_deref()
        && !matches!(model, "Meetup" | "MeetupEvent")
    {
        console.error(format!("Unsupported model: {model}"));
        return Ok(FAILURE);
    }
    let Some(keys) = parse_keys(secret) else {
        console.error(UNDECODABLE_KEY);
        return Ok(FAILURE);
    };
    let relays = outbox::write_relays(&keys.public_key(), &config, config.publish_relays()).await;
    if relays.is_empty() {
        console.error("No relays configured (NOSTR_RELAYS).");
        return Ok(FAILURE);
    }

    let max_seconds = php::int_cast(&max_seconds).max(0);
    let mut run = Run {
        config,
        pubkey: keys.public_key().to_hex(),
        keys,
        force,
        limit: usize::try_from(php::int_cast(&limit).max(0)).unwrap_or(usize::MAX),
        per_relay: u64::try_from(php::int_cast(&per_relay).max(0)).unwrap_or(u64::MAX),
        sender: Sender::new(&sleep),
        relays: relays.iter().map(|relay| (relay.clone(), Stats::default())).collect(),
    };
    let started_at = laravel::now().timestamp();
    let mut checked = 0;
    'models: for name in ["MeetupEvent", "Meetup"] {
        if model.as_deref().is_some_and(|model| model != name) {
            continue;
        }
        let candidates = run.candidates(name).await?;
        for batch in candidates.chunks(D_TAGS_PER_FILTER) {
            if max_seconds > 0 && started_at.diff_in_seconds(&laravel::now().timestamp()) >= max_seconds {
                console.warn(format!(
                    "Time budget of {max_seconds} s used up; the rest waits for the next run."
                ));
                break 'models;
            }
            run.process_batch(batch, console).await?;
            checked += batch.len();
            if force && let Some(last) = batch.last() {
                let cursor = format!("{}|{}", last.sort_key, last.record.id());
                cache::put(
                    &format!("{CURSOR_CACHE_PREFIX}{name}"),
                    cursor,
                    CURSOR_LIFETIME_DAYS.days(),
                )
                .await?;
            }
        }
    }

    Ok(run.report(checked, console))
}

struct Run {
    config: NostrConfig,
    keys: Keys,
    pubkey: String,
    force: bool,
    limit: usize,
    per_relay: u64,
    sender: Sender,
    /// Every configured relay with what this run found and did there, in configured order.
    relays: Vec<(String, Stats)>,
}

#[derive(Debug, Default)]
struct Stats {
    held: u64,
    missing: u64,
    sent: u64,
    accepted: u64,
    refused: u64,
    deferred: u64,
    /// The first thing worth knowing about the relay in this run.
    note: Option<String>,
}

impl Stats {
    fn unread(&self) -> bool {
        self.note.as_deref().is_some_and(|note| note.starts_with("not read"))
    }
}

/// A record due for a check, with the key of its place in the rotation.
struct Candidate {
    record: Record,
    /// The event's start, or a calendar's nearest upcoming start, in microseconds.
    sort_key: i64,
}

impl Record {
    fn d_tag(&self) -> String {
        match self {
            Self::Event(event) => calendar::event_d_tag(event.id),
            Self::Meetup(meetup) => calendar::calendar_d_tag(meetup.id),
        }
    }

    /// Checked again right before a send: the date may have been cancelled or passed since the
    /// batch was read, and a calendar is sent only while it lists an upcoming date.
    async fn may_be_sent(&self, config: &NostrConfig) -> laravel::Result<bool> {
        match self {
            Self::Event(event) => {
                MeetupEvent::query()
                    .filter(MeetupEvent::id.eq(event.id) & MeetupEvent::cancelled_at.is_null() & upcoming(config))
                    .exists()
                    .await
            }
            Self::Meetup(meetup) => {
                MeetupEvent::query()
                    .filter(
                        MeetupEvent::meetup_id.eq(meetup.id)
                            & MeetupEvent::nostr_coordinate.is_not_null()
                            & MeetupEvent::cancelled_at.is_null()
                            & upcoming(config),
                    )
                    .exists()
                    .await
            }
        }
    }
}

/// What a batch wants on the relays for one `d` tag.
struct Wanted<'a> {
    record: &'a Record,
    payload: Payload,
    fingerprint: String,
}

impl Run {
    /// The upcoming records under the configured key, nearest first; with a limit, the next slice
    /// after the cursor of the last forced run, wrapping around to the start.
    async fn candidates(&self, model: &str) -> laravel::Result<Vec<Candidate>> {
        let mut order = match model {
            "Meetup" => self.calendar_order().await?,
            _ => self.date_order().await?,
        };
        if self.limit > 0 {
            let cursor: Option<String> = match self.force {
                true => cache::get(&format!("{CURSOR_CACHE_PREFIX}{model}")).await?,
                false => None,
            };
            let mut offset = 0;
            if let Some((key, id)) = cursor.as_deref().and_then(|cursor| cursor.split_once('|')) {
                let (key, id) = (php::int_cast(key), php::int_cast(id));
                for (position, (sort_key, record_id)) in order.iter().enumerate() {
                    if *sort_key < key || (*sort_key == key && *record_id <= id) {
                        offset = position + 1;
                    }
                }
            }
            order.rotate_left(offset);
            order.truncate(self.limit);
        }

        let ids: Vec<i64> = order.iter().map(|(_, id)| *id).collect();
        let mut records: HashMap<i64, Record> = match model {
            "Meetup" => Meetup::query()
                .with(Meetup::city.with((City::country, City::region)))
                .filter(Meetup::id.is_in(ids))
                .get()
                .await?
                .into_iter()
                .map(|meetup| (meetup.id, Record::Meetup(meetup)))
                .collect(),
            _ => MeetupEvent::query()
                .with(MeetupEvent::meetup.with(Meetup::city.with((City::country, City::region))))
                .filter(MeetupEvent::id.is_in(ids))
                .get()
                .await?
                .into_iter()
                .map(|event| (event.id, Record::Event(event)))
                .collect(),
        };

        Ok(order
            .into_iter()
            .filter_map(|(sort_key, id)| records.remove(&id).map(|record| Candidate { record, sort_key }))
            .collect())
    }

    /// Upcoming dates published under the configured key, by start then id.
    async fn date_order(&self) -> laravel::Result<Vec<(i64, i64)>> {
        let prefix = format!("{}:{}:", calendar::KIND_TIME_BASED_EVENT, self.pubkey);
        let events = MeetupEvent::query()
            .filter(
                MeetupEvent::nostr_coordinate.starts_with(prefix)
                    & MeetupEvent::cancelled_at.is_null()
                    & upcoming(&self.config)
                    & MeetupEvent::meetup.exists_where(Meetup::nostr_publishing_enabled.eq(true)),
            )
            .order_by(MeetupEvent::start)
            .order_by(MeetupEvent::id)
            .get()
            .await?;

        Ok(events.iter().map(|event| (sort_key(event.start), event.id)).collect())
    }

    /// Calendars published under the configured key that list an upcoming date, by their nearest
    /// upcoming date then id.
    async fn calendar_order(&self) -> laravel::Result<Vec<(i64, i64)>> {
        let events = MeetupEvent::query()
            .filter(
                MeetupEvent::nostr_coordinate.is_not_null()
                    & MeetupEvent::cancelled_at.is_null()
                    & upcoming(&self.config),
            )
            .get()
            .await?;
        let mut nearest: HashMap<i64, Timestamp> = HashMap::new();
        for event in &events {
            let start = nearest.entry(event.meetup_id).or_insert(event.start);
            *start = (*start).min(event.start);
        }

        let prefix = format!("{}:{}:", calendar::KIND_CALENDAR, self.pubkey);
        let meetups = Meetup::query()
            .filter(
                Meetup::nostr_publishing_enabled.eq(true)
                    & Meetup::nostr_coordinate.starts_with(prefix)
                    & Meetup::id.is_in(nearest.keys().copied().collect::<Vec<_>>()),
            )
            .get()
            .await?;
        let mut order: Vec<(i64, i64)> = meetups
            .iter()
            .map(|meetup| (sort_key(nearest[&meetup.id]), meetup.id))
            .collect();
        order.sort_unstable();

        Ok(order)
    }

    async fn process_batch(&mut self, batch: &[Candidate], console: &mut Console) -> laravel::Result<()> {
        let mut wanted: Vec<(String, Wanted)> = Vec::with_capacity(batch.len());
        for candidate in batch {
            let payload = candidate.record.payload(&self.pubkey).await?;
            let fingerprint = payload.fingerprint();
            let d_tag = candidate.record.d_tag();
            wanted.retain(|(existing, _)| *existing != d_tag);
            wanted.push((
                d_tag,
                Wanted {
                    record: &candidate.record,
                    payload,
                    fingerprint,
                },
            ));
        }
        let Some(first) = batch.first() else {
            return Ok(());
        };
        let kind = match first.record {
            Record::Meetup(_) => calendar::KIND_CALENDAR,
            Record::Event(_) => calendar::KIND_TIME_BASED_EVENT,
        };
        let d_tags: Vec<String> = wanted.iter().map(|(d_tag, _)| d_tag.clone()).collect();

        let mut held: Vec<(usize, HashMap<String, Event>)> = Vec::new();
        for index in 0..self.relays.len() {
            if let Some(copies) = self.read_relay(index, kind, &d_tags).await {
                held.push((index, copies));
            }
        }

        for (d_tag, want) in &wanted {
            let mut winner: Option<&Event> = None;
            let mut missing_on = Vec::new();
            for (index, copies) in &held {
                let copy = copies.get(d_tag);
                if let Some(copy) = copy
                    && winner.is_none_or(|current| replaces(copy, current))
                {
                    winner = Some(copy);
                }
                let stats = &mut self.relays[*index].1;
                if copy.is_some_and(|copy| fingerprint_of(copy) == want.fingerprint) {
                    stats.held += 1;
                } else {
                    stats.missing += 1;
                    missing_on.push(*index);
                }
            }
            if missing_on.is_empty() || !self.force {
                continue;
            }
            let winner = winner.cloned();
            self.send(want, winner, &missing_on, console).await?;
        }

        Ok(())
    }

    /// The relay's best copy of each asked `d` tag, or nothing when its answer cannot be trusted
    /// to be complete; a relay that failed once in this run is not asked again.
    async fn read_relay(&mut self, index: usize, kind: u32, d_tags: &[String]) -> Option<HashMap<String, Event>> {
        let (relay, stats) = &mut self.relays[index];
        if stats.unread() {
            return None;
        }
        let author = PublicKey::from_hex(&self.pubkey).ok()?;
        let filter = Filter::new()
            .kind(Kind::from(u16::try_from(kind).ok()?))
            .author(author)
            .identifiers(d_tags.iter().cloned())
            .limit(d_tags.len());
        let read = relay::read(relay, std::slice::from_ref(&filter), READ_TIMEOUT).await;
        if let Some(failure) = read.failure {
            stats.note = Some(format!("not read: {failure}"));
            return None;
        }

        let mut copies: HashMap<String, Event> = HashMap::new();
        for event in read.events {
            if event.pubkey.to_hex() != self.pubkey || u32::from(event.kind.as_u16()) != kind {
                continue;
            }
            let Some(d_tag) = d_tag_of(&event).filter(|d_tag| d_tags.contains(d_tag)) else {
                continue;
            };
            if copies.get(&d_tag).is_none_or(|current| replaces(&event, current)) {
                copies.insert(d_tag, event);
            }
        }

        Some(copies)
    }

    /// Offers the record to the relays missing it, within each relay's cap: the newest copy
    /// verbatim when it already is the current version, otherwise freshly signed, dated after
    /// every copy so it replaces them.
    async fn send(
        &mut self,
        want: &Wanted<'_>,
        winner: Option<Event>,
        missing_on: &[usize],
        console: &mut Console,
    ) -> laravel::Result<()> {
        if !want.record.may_be_sent(&self.config).await? {
            return Ok(());
        }
        let mut targets = Vec::new();
        for &index in missing_on {
            let (relay, stats) = &mut self.relays[index];
            if self.per_relay > 0 && stats.sent >= self.per_relay {
                stats.deferred += 1;
                continue;
            }
            targets.push(relay.clone());
        }
        if targets.is_empty() {
            return Ok(());
        }

        let forwarded = winner
            .as_ref()
            .is_some_and(|winner| fingerprint_of(winner) == want.fingerprint);
        let event = match winner {
            Some(winner) if forwarded => winner,
            winner => {
                let after_winner = winner.map_or(0, |winner| unix(winner.created_at) + 1);
                sign(&want.payload, now().max(after_winner), &self.keys)
            }
        };
        let answers = self.sender.send(&event, &targets).await;
        for answer in &answers.answers {
            let Some((_, stats)) = self.relays.iter_mut().find(|(relay, _)| *relay == answer.relay) else {
                continue;
            };
            if !answer.offered {
                stats.deferred += 1;
                stats.note = stats.note.take().or_else(|| answer.message.clone());
                continue;
            }
            stats.sent += 1;
            if answer.accepted {
                stats.accepted += 1;
            } else {
                stats.refused += 1;
                stats.note = stats
                    .note
                    .take()
                    .or_else(|| Some(format!("refused: {}", answer.message.as_deref().unwrap_or("no answer"))));
            }
        }
        if !forwarded && answers.accepted_count() > 0 {
            remember(want.record.table(), want.record.id(), &want.payload).await?;
        }
        console.line(format!(
            "  {} kind {} d={} ({}): {}",
            if forwarded { "forwarded" } else { "signed" },
            event.kind.as_u16(),
            d_tag_of(&event).as_deref().unwrap_or("?"),
            &event.id.to_hex()[..12],
            answers.summary()
        ));

        Ok(())
    }

    fn report(&self, checked: usize, console: &mut Console) -> u8 {
        console.new_line();
        console.line(format!(
            "{} {checked} upcoming record(s) on {} relay(s).",
            if self.force { "Checked" } else { "DRY RUN — checked" },
            self.relays.len()
        ));
        let (mut readable, mut missing) = (0, 0);
        for (relay, stats) in &self.relays {
            readable += usize::from(!stats.unread());
            missing += stats.missing;
            let sent = match self.force {
                true => format!(
                    ", sent {} (accepted {}, refused {}), deferred {}",
                    stats.sent, stats.accepted, stats.refused, stats.deferred
                ),
                false => String::new(),
            };
            let note = stats
                .note
                .as_deref()
                .map(|note| format!(" — {note}"))
                .unwrap_or_default();
            console.line(format!(
                "  {relay:<36} held {}, missing {}{sent}{note}",
                stats.held, stats.missing
            ));
            if self.force && (stats.refused > 0 || stats.unread()) {
                tracing::warn!(
                    relay,
                    held = stats.held,
                    missing = stats.missing,
                    sent = stats.sent,
                    accepted = stats.accepted,
                    refused = stats.refused,
                    deferred = stats.deferred,
                    note = stats.note,
                    "Nostr calendar rebroadcast: relay refused or could not be read"
                );
            }
        }
        if !self.force {
            console.warn(format!(
                "Nothing was sent. {missing} event copies are missing; re-run with --force to send them."
            ));
        }

        if readable == 0 && checked > 0 { FAILURE } else { SUCCESS }
    }
}

fn sort_key(start: Timestamp) -> i64 {
    start.as_microsecond()
}

/// NIP-01's order of two versions of one replaceable event: the newer wins, and of two equally old
/// the one with the lower id.
fn replaces(candidate: &Event, current: &Event) -> bool {
    if candidate.created_at != current.created_at {
        return candidate.created_at > current.created_at;
    }

    candidate.id.to_hex() < current.id.to_hex()
}

fn fingerprint_of(event: &Event) -> String {
    Payload {
        kind: u32::from(event.kind.as_u16()),
        tags: event.tags.iter().map(|tag| tag.as_slice().to_vec()).collect(),
        content: event.content.clone(),
    }
    .fingerprint()
}

fn d_tag_of(event: &Event) -> Option<String> {
    event
        .tags
        .iter()
        .find(|tag| tag.as_slice().first().is_some_and(|name| name == "d"))
        .and_then(|tag| tag.as_slice().get(1).cloned())
}

fn unix(at: NostrTimestamp) -> i64 {
    i64::try_from(at.as_secs()).unwrap_or(i64::MAX)
}
