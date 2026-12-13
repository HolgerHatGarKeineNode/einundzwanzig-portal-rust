//! `nostr:publish-calendar` and `nostr:republish-calendar`: the NIP-52 calendar of every opted-in
//! meetup (kind 31924) and its events (kind 31923), signed with `NOSTR_PUBLISHER_NSEC`.
//!
//! Both kinds are parameterized-replaceable, so a re-send under the same `d` tag replaces the
//! previous version on the relays. A cancelled event is not deleted (NIP-09) but re-sent with the
//! cancellation marker, as the PHP app does.

use std::time::Duration;

use laravel::console::{Console, command};
use laravel::db::{self, Values, col};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use nostr::event::Event;
use nostr::key::Keys;
use serde::Serialize;

use super::{FAILURE, SUCCESS, calendar_event, calendar_meetup, normalised_meetup_text, unix_seconds, upcoming};
use crate::changes::{self, Action};
use crate::config::services::NostrConfig;
use crate::models::{City, Meetup, MeetupEvent};
use crate::nostr::event::{parse_keys, sign};
use crate::nostr::relay::{Broadcast, Transmitter};
use crate::nostr::{Payload, calendar, outbox};
use crate::php;

/// A run starts every five minutes; it stops starting new transmissions well before the next.
const RUN_BUDGET_SECONDS: i64 = 240;

/// `NostrPublishFailures::MAX_ATTEMPTS`: rejections of one payload before a record stops blocking
/// the queue.
const MAX_ATTEMPTS: i16 = 3;

/// Publish the unpublished calendars (`--model=Meetup`) or events (`--model=MeetupEvent`) to Nostr,
/// a batch per run.
#[command("nostr:publish-calendar")]
async fn publish(
    /// Meetup or MeetupEvent.
    #[arg(long)]
    model: Option<String>,
    /// Publish at most this many records in one run.
    #[arg(long, default_value = "25")]
    limit: String,
    /// Seconds to wait between two transmissions.
    #[arg(long, default_value = "1")]
    sleep: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let config = laravel::config().section::<NostrConfig>().clone();
    let Some(secret) = php::truthy(config.publisher_key.as_deref()) else {
        console.error("NOSTR_PUBLISHER_NSEC ist nicht gesetzt.");
        return Ok(FAILURE);
    };
    let model = model.unwrap_or_default();
    let limit = u64::try_from(php::int_cast(&limit).max(1)).unwrap_or(1);
    let records: Vec<Record> = match model.as_str() {
        "Meetup" => Meetup::query()
            .with(Meetup::city.with((City::country, City::region)))
            .filter(
                Meetup::nostr_coordinate.is_null()
                    & Meetup::nostr_publishing_enabled.eq(true)
                    & Meetup::meetup_events.exists_where(MeetupEvent::cancelled_at.is_null() & upcoming(&config)),
            )
            .order_by(Meetup::created_at)
            .order_by(Meetup::id)
            .limit(limit)
            .get()
            .await?
            .into_iter()
            .map(Record::Meetup)
            .collect(),
        "MeetupEvent" => MeetupEvent::query()
            .with(MeetupEvent::meetup.with(Meetup::city.with((City::country, City::region))))
            .filter(
                MeetupEvent::nostr_coordinate.is_null()
                    & MeetupEvent::cancelled_at.is_null()
                    & upcoming(&config)
                    & MeetupEvent::meetup.exists_where(Meetup::nostr_publishing_enabled.eq(true)),
            )
            .order_by(MeetupEvent::start)
            .order_by(MeetupEvent::id)
            .limit(limit)
            .get()
            .await?
            .into_iter()
            .map(Record::Event)
            .collect(),
        _ => {
            console.error(format!("Unsupported model: {model}"));
            return Ok(FAILURE);
        }
    };
    if records.is_empty() {
        console.info(format!("No unpublished items for model: {model}"));
        return Ok(SUCCESS);
    }
    let Some(keys) = parse_keys(secret) else {
        console.error(UNDECODABLE_KEY);
        return Ok(FAILURE);
    };

    let relays = outbox::write_relays(&keys.public_key(), &config, config.publish_relays()).await;
    let mut run = PublishRun {
        model,
        pubkey: keys.public_key().to_hex(),
        keys,
        quorum: config.quorum(relays.len()),
        relays,
        sender: Sender::new(&sleep),
        started_at: laravel::now().timestamp(),
        meetups_with_new_events: Vec::new(),
    };
    let mut result = SUCCESS;
    let mut given_up = Vec::new();
    let mut accepted_something = false;
    for mut record in records {
        if run.budget_used_up() {
            console.warn(format!(
                "Run budget of {RUN_BUDGET_SECONDS} s used up; the remaining records wait for the next run."
            ));
            break;
        }
        let payload = record.payload(&run.pubkey).await?;
        let created_at = now();
        if record.has_given_up_on(&payload) {
            run.report_skipped(&record, console);
            given_up.push((record, payload, created_at));
            continue;
        }
        if !run.publish(&mut record, &payload, created_at, console).await? {
            result = FAILURE;
            break;
        }
        accepted_something = true;
    }
    if accepted_something {
        run.reoffer(given_up, console).await?;
    }
    for meetup in std::mem::take(&mut run.meetups_with_new_events) {
        run.refresh_calendar(&meetup, console).await?;
    }

    Ok(result)
}

/// One run of `nostr:publish-calendar`.
struct PublishRun {
    model: String,
    keys: Keys,
    pubkey: String,
    quorum: usize,
    relays: Vec<String>,
    sender: Sender,
    started_at: Timestamp,
    /// The meetups whose calendar lists one more event once this run is done, in first-seen order.
    meetups_with_new_events: Vec<Meetup>,
}

impl PublishRun {
    fn budget_used_up(&self) -> bool {
        self.started_at.diff_in_seconds(&laravel::now().timestamp()) >= RUN_BUDGET_SECONDS
    }

    /// A record skipped for its rejected payload gets one more chance once the relays have proven
    /// in this run that they accept the publisher's events at all.
    async fn reoffer(&mut self, given_up: Vec<(Record, Payload, i64)>, console: &mut Console) -> laravel::Result<()> {
        for (mut record, payload, created_at) in given_up {
            if self.budget_used_up() {
                console.warn(format!(
                    "Run budget of {RUN_BUDGET_SECONDS} s used up; the remaining re-offers wait for the next run."
                ));
                break;
            }
            console.info(format!(
                "Re-offering {} #{}: the relays accepted another record in this run.",
                self.model,
                record.id()
            ));
            if !self.publish(&mut record, &payload, created_at, console).await? {
                console.warn(format!(
                    "Re-offered {} #{} and the relays rejected it again although they accepted another record in this run; its payload needs a change.",
                    self.model,
                    record.id()
                ));
                tracing::warn!(
                    model = self.model,
                    id = record.id(),
                    attempts = record.attempts(),
                    "Nostr calendar publish re-offer rejected"
                );
            }
        }

        Ok(())
    }

    fn report_skipped(&self, record: &Record, console: &mut Console) {
        console.warn(format!(
            "Skipping {} #{} after {} rejected transmissions of the same payload; the rest of the batch continues and the record is retried when its payload changes.",
            self.model,
            record.id(),
            record.attempts()
        ));
        tracing::warn!(
            model = self.model,
            id = record.id(),
            attempts = record.attempts(),
            "Nostr calendar publish skipped after repeated failures"
        );
    }

    /// Published only once the quorum of relays accepted it; a miss counts against this payload.
    async fn publish(
        &mut self,
        record: &mut Record,
        payload: &Payload,
        created_at: i64,
        console: &mut Console,
    ) -> laravel::Result<bool> {
        let answers = self
            .sender
            .send(&sign(payload, created_at, &self.keys), &self.relays)
            .await;
        if !answers.reached(self.quorum) {
            let attempts = record.record_failure(payload).await?;
            console.error(format!(
                "Failed to publish calendar event for {} #{} (attempt {attempts} with this payload): {}",
                self.model,
                record.id(),
                answers.summary()
            ));
            tracing::warn!(
                model = self.model,
                id = record.id(),
                attempt = attempts,
                quorum = self.quorum,
                relays = answers.summary(),
                "Nostr calendar publish missed the relay quorum"
            );
            return Ok(false);
        }

        record.store_coordinate(record.coordinate(&self.pubkey)).await?;
        remember(record.table(), record.id(), payload).await?;
        record.clear_failures().await?;
        console.info(format!(
            "Published calendar event for {} #{}: {}",
            self.model,
            record.id(),
            answers.summary()
        ));
        if let Record::Event(event) = record
            && !self
                .meetups_with_new_events
                .iter()
                .any(|meetup| meetup.id == event.meetup_id)
        {
            self.meetups_with_new_events.push((*event.meetup).clone());
        }

        Ok(true)
    }

    /// The PHP app's `refreshCalendarFor`: a calendar lists its events in `a` tags, so it goes out
    /// again once one more event is published.
    async fn refresh_calendar(&mut self, meetup: &Meetup, console: &mut Console) -> laravel::Result<()> {
        if meetup.nostr_coordinate.is_none() {
            console.info(format!(
                "Calendar for Meetup #{} is not published yet — it will include this event when it is.",
                meetup.id
            ));
            return Ok(());
        }

        let payload =
            calendar::meetup_payload(&calendar_meetup(meetup), &published_event_coordinates(meetup.id).await?);
        let answers = self.sender.send(&sign(&payload, now(), &self.keys), &self.relays).await;
        if !answers.reached(self.quorum) {
            console.warn(format!(
                "Published the event but could not refresh the calendar for Meetup #{}; it will be retried: {}",
                meetup.id,
                answers.summary()
            ));
            return Ok(());
        }
        remember("meetups", meetup.id, &payload).await?;
        console.info(format!("Refreshed calendar for Meetup #{}", meetup.id));

        Ok(())
    }
}

/// The transmissions of one run: one transmitter, so a relay that refused twice in a row sits
/// out the rest, and a pause of `--sleep` seconds before every transmission but the first.
pub(super) struct Sender {
    transmitter: Transmitter,
    pause: Duration,
    transmitted: bool,
}

impl Sender {
    pub(super) fn new(sleep: &str) -> Self {
        Self {
            transmitter: Transmitter::default(),
            pause: pause_between(php::float_cast(sleep).max(0.0)),
            transmitted: false,
        }
    }

    pub(super) async fn send(&mut self, event: &Event, relays: &[String]) -> Broadcast {
        if self.transmitted && !self.pause.is_zero() {
            tokio::time::sleep(self.pause).await;
        }
        self.transmitted = true;

        self.transmitter.transmit(event, relays).await
    }
}

/// Re-send published calendars and events so a payload fix reaches the ones already on the relays.
/// A dry run unless `--force`.
#[command("nostr:republish-calendar")]
#[allow(clippy::too_many_arguments)]
async fn republish(
    /// Meetup or MeetupEvent; omit to do both.
    #[arg(long)]
    model: Option<String>,
    /// Restrict to one meetup, by id or slug.
    #[arg(long)]
    meetup: Option<String>,
    /// Only records whose payload the current code no longer builds the same way.
    #[arg(long)]
    changed: bool,
    /// Stop after this many records; 0 means no limit.
    #[arg(long, default_value = "0")]
    limit: String,
    /// Seconds to wait between records.
    #[arg(long, default_value = "2")]
    sleep: String,
    /// Actually transmit. Without it this command is a dry run.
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

    let mut only_meetup = None;
    if let Some(filter) = meetup.as_deref() {
        let Some(found) = find_meetup(filter).await? else {
            console.error(format!("No meetup matches: {filter}"));
            return Ok(FAILURE);
        };
        only_meetup = Some(found.id);
    }
    let Some(keys) = parse_keys(secret) else {
        console.error(UNDECODABLE_KEY);
        return Ok(FAILURE);
    };
    let pubkey = keys.public_key().to_hex();

    let mut records = records(&config, model.as_deref(), only_meetup).await?;
    let mut skipped = 0;
    if changed {
        let candidates = records.len();
        let mut stale = Vec::new();
        for record in records {
            let payload = record.payload(&pubkey).await?;
            if !under_configured_key(&record, &pubkey, console) {
                skipped += 1;
            } else if record.stored_fingerprint() != Some(payload.fingerprint().as_str()) {
                stale.push(record);
            }
        }
        records = stale;
        console.line(format!(
            "Checked {candidates} published record(s): {} carry a payload this code no longer builds.",
            records.len()
        ));
    }

    let limit = php::int_cast(&limit).max(0);
    if limit > 0 {
        records.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
    }
    if records.is_empty() {
        console.info("Nothing to republish.");
        if skipped > 0 {
            console.warn(format!("Skipped {skipped} record(s) published under another key."));
        }
        return Ok(SUCCESS);
    }

    let pause = php::float_cast(&sleep).max(0.0);
    console.line(if force {
        format!("Republishing {} record(s), {} s apart.", records.len(), seconds(pause))
    } else {
        format!("DRY RUN — would republish {} record(s).", records.len())
    });

    let relays = outbox::write_relays(&keys.public_key(), &config, config.publish_relays()).await;
    let (quorum, mut sender) = (config.quorum(relays.len()), Sender::new(&sleep));
    let (mut sent, mut failed) = (0, 0);
    for record in &records {
        let payload = record.payload(&pubkey).await?;
        if !under_configured_key(record, &pubkey, console) {
            skipped += 1;
            continue;
        }
        let created_at = now();
        console.line(describe(&payload, created_at));
        if console.is_verbose() {
            console.line(format!("  {}", unsigned_json(&payload, created_at)));
        }
        if !force {
            continue;
        }

        let answers = sender.send(&sign(&payload, created_at, &keys), &relays).await;
        if answers.reached(quorum) {
            remember(record.table(), record.id(), &payload).await?;
            sent += 1;
        } else {
            console.error(format!(
                "Failed to republish {} #{} ({}): {}",
                record.class(),
                record.id(),
                record.coordinate(&pubkey),
                answers.summary()
            ));
            failed += 1;
        }
    }

    console.new_line();
    if !force {
        console.warn(format!(
            "Nothing was sent. Re-run with --force to transmit to {} relay(s).",
            relays.len()
        ));
        return Ok(SUCCESS);
    }
    console.info(format!("Republished {sent}, failed {failed}, skipped {skipped}."));

    Ok(if failed == 0 { SUCCESS } else { FAILURE })
}

pub(super) const UNDECODABLE_KEY: &str =
    "NOSTR_PUBLISHER_NSEC is set but could not be decoded as an nsec or hex private key.";

/// A published meetup event or meetup calendar.
pub(super) enum Record {
    Event(MeetupEvent),
    Meetup(Meetup),
}

impl Record {
    pub(super) fn id(&self) -> i64 {
        match self {
            Self::Event(event) => event.id,
            Self::Meetup(meetup) => meetup.id,
        }
    }

    fn class(&self) -> &'static str {
        match self {
            Self::Event(_) => "MeetupEvent",
            Self::Meetup(_) => "Meetup",
        }
    }

    pub(super) fn table(&self) -> &'static str {
        match self {
            Self::Event(_) => "meetup_events",
            Self::Meetup(_) => "meetups",
        }
    }

    fn stored_coordinate(&self) -> Option<&str> {
        match self {
            Self::Event(event) => event.nostr_coordinate.as_deref(),
            Self::Meetup(meetup) => meetup.nostr_coordinate.as_deref(),
        }
    }

    fn stored_fingerprint(&self) -> Option<&str> {
        match self {
            Self::Event(event) => event.nostr_payload_hash.as_deref(),
            Self::Meetup(meetup) => meetup.nostr_payload_hash.as_deref(),
        }
    }

    /// How often the relays rejected the payload in `failed_hash` in a row.
    fn attempts(&self) -> i16 {
        match self {
            Self::Event(event) => event.nostr_publish_attempts,
            Self::Meetup(meetup) => meetup.nostr_publish_attempts,
        }
    }

    fn failed_hash(&self) -> Option<&str> {
        match self {
            Self::Event(event) => event.nostr_publish_failed_hash.as_deref(),
            Self::Meetup(meetup) => meetup.nostr_publish_failed_hash.as_deref(),
        }
    }

    /// `NostrPublishFailures::hasGivenUpOn`: this very payload was rejected three times in a row.
    fn has_given_up_on(&self, payload: &Payload) -> bool {
        self.attempts() >= MAX_ATTEMPTS && self.failed_hash() == Some(payload.fingerprint().as_str())
    }

    /// `NostrPublishFailures::recordFailure`: one more rejection of the same payload, or the first
    /// of a changed one. The new count.
    async fn record_failure(&mut self, payload: &Payload) -> laravel::Result<i16> {
        let fingerprint = payload.fingerprint();
        let attempts = match self.failed_hash() == Some(fingerprint.as_str()) {
            true => self.attempts().saturating_add(1),
            false => 1,
        };
        self.write_failures(attempts, Some(fingerprint)).await?;

        Ok(attempts)
    }

    /// `NostrPublishFailures::clear`, which leaves a clean record unwritten.
    async fn clear_failures(&mut self) -> laravel::Result<()> {
        if self.attempts() == 0 && self.failed_hash().is_none() {
            return Ok(());
        }

        self.write_failures(0, None).await
    }

    /// Written past the model like the fingerprint, so neither `updated_at` nor the change feed
    /// sees a rejection.
    async fn write_failures(&mut self, attempts: i16, failed_hash: Option<String>) -> laravel::Result<()> {
        db::table(self.table())
            .filter(col("id").eq(self.id()))
            .update(
                Values::new()
                    .set("nostr_publish_attempts", attempts)
                    .set("nostr_publish_failed_hash", failed_hash.clone()),
            )
            .await?;
        match self {
            Self::Event(event) => {
                (event.nostr_publish_attempts, event.nostr_publish_failed_hash) = (attempts, failed_hash)
            }
            Self::Meetup(meetup) => {
                (meetup.nostr_publish_attempts, meetup.nostr_publish_failed_hash) = (attempts, failed_hash);
            }
        }

        Ok(())
    }

    /// `kind:pubkey:d`, the address the record has under `pubkey`.
    fn coordinate(&self, pubkey: &str) -> String {
        match self {
            Self::Event(event) => calendar::event_coordinate(pubkey, event.id),
            Self::Meetup(meetup) => calendar::calendar_coordinate(pubkey, meetup.id),
        }
    }

    pub(super) async fn payload(&self, pubkey: &str) -> laravel::Result<Payload> {
        Ok(match self {
            Self::Event(event) => {
                let meetup = calendar_meetup(&event.meetup);
                calendar::meetup_event_payload(&calendar_event(event)?, &meetup, pubkey)
            }
            Self::Meetup(meetup) => {
                calendar::meetup_payload(&calendar_meetup(meetup), &published_event_coordinates(meetup.id).await?)
            }
        })
    }

    /// Saved like the PHP model: `updated_at` moves and the change feed records it; a meetup
    /// event also moves its meetup's activity, as the event observer did.
    async fn store_coordinate(&mut self, coordinate: String) -> laravel::Result<()> {
        match self {
            Self::Event(event) => {
                update!(event {
                    nostr_coordinate: Some(coordinate)
                })
                .await?;
                changes::meetup_event(event, Action::Updated, None, None).await?;
                if let Some(mut meetup) = Meetup::find(event.meetup_id).await? {
                    meetup.recalculate_activity(None).await?;
                }
            }
            Self::Meetup(meetup) => {
                let (name, intro) = normalised_meetup_text(meetup);
                update!(meetup {
                    nostr_coordinate: Some(coordinate),
                    name: name,
                    intro: intro,
                })
                .await?;
                changes::meetup(meetup, Action::Updated, None).await?;
            }
        }

        Ok(())
    }
}

/// The PHP command's `records()`: upcoming events first, in start order, then the calendars that
/// list at least one of them; only meetups that still opt in.
async fn records(config: &NostrConfig, model: Option<&str>, only_meetup: Option<i64>) -> laravel::Result<Vec<Record>> {
    let mut records = Vec::new();
    if model != Some("Meetup") {
        let mut events = MeetupEvent::query()
            .with(MeetupEvent::meetup.with(Meetup::city.with((City::country, City::region))))
            .filter(
                MeetupEvent::nostr_coordinate.is_not_null()
                    & upcoming(config)
                    & MeetupEvent::meetup.exists_where(Meetup::nostr_publishing_enabled.eq(true)),
            );
        if let Some(meetup_id) = only_meetup {
            events = events.filter(MeetupEvent::meetup_id.eq(meetup_id));
        }
        let events = events
            .order_by(MeetupEvent::start)
            .order_by(MeetupEvent::id)
            .get()
            .await?;
        records.extend(events.into_iter().map(Record::Event));
    }
    if model != Some("MeetupEvent") {
        let mut meetups = Meetup::query()
            .with(Meetup::city.with((City::country, City::region)))
            .filter(
                Meetup::nostr_coordinate.is_not_null()
                    & Meetup::nostr_publishing_enabled.eq(true)
                    & Meetup::meetup_events
                        .exists_where(MeetupEvent::nostr_coordinate.is_not_null() & upcoming(config)),
            );
        if let Some(meetup_id) = only_meetup {
            meetups = meetups.filter(Meetup::id.eq(meetup_id));
        }
        let meetups = meetups.order_by(Meetup::id).get().await?;
        records.extend(meetups.into_iter().map(Record::Meetup));
    }

    Ok(records)
}

/// `where slug = ? or id = ?`, the id only when the filter is all digits, as `ctype_digit` decides.
async fn find_meetup(filter: &str) -> laravel::Result<Option<Meetup>> {
    let id = (!filter.is_empty() && filter.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| php::int(filter))
        .flatten();
    let query = match id {
        Some(id) => Meetup::query().filter(Meetup::slug.eq(filter) | Meetup::id.eq(id)),
        None => Meetup::query().filter(Meetup::slug.eq(filter)),
    };

    query.order_by(Meetup::id).first().await
}

/// The stored coordinates of a meetup's published upcoming events, cancelled ones included, in
/// start order, as its calendar lists them.
async fn published_event_coordinates(meetup_id: i64) -> laravel::Result<Vec<String>> {
    let config = laravel::config().section::<NostrConfig>().clone();
    let events = MeetupEvent::query()
        .filter(MeetupEvent::meetup_id.eq(meetup_id) & MeetupEvent::nostr_coordinate.is_not_null() & upcoming(&config))
        .order_by(MeetupEvent::start)
        .order_by(MeetupEvent::id)
        .get()
        .await?;

    Ok(events.into_iter().filter_map(|event| event.nostr_coordinate).collect())
}

/// A record whose stored coordinate names another key is left alone: re-sending it would publish
/// a second copy under the configured key instead of replacing the first.
fn under_configured_key(record: &Record, pubkey: &str, console: &mut Console) -> bool {
    let coordinate = record.coordinate(pubkey);
    if record.stored_coordinate() == Some(coordinate.as_str()) {
        return true;
    }
    console.warn(format!(
        "Skipped {} #{}: stored as {} but the configured key would publish it as {coordinate}.",
        record.class(),
        record.id(),
        record.stored_coordinate().unwrap_or_default(),
    ));

    false
}

/// `NostrPayloadFingerprint::remember`: written past the model, so neither `updated_at` nor the
/// change feed sees it.
pub(super) async fn remember(table: &str, id: i64, payload: &Payload) -> laravel::Result<()> {
    db::table(table)
        .filter(col("id").eq(id))
        .update(Values::new().set("nostr_payload_hash", payload.fingerprint()))
        .await?;

    Ok(())
}

pub(super) fn now() -> i64 {
    unix_seconds(laravel::now().timestamp())
}

/// `  kind 31923  d=meetup-event-12           created_at=…  start_tzid=Europe/Berlin`.
fn describe(payload: &Payload, created_at: i64) -> String {
    let tag = |name: &str| {
        let mut tags = payload
            .tags
            .iter()
            .filter(|tag| tag.first().is_some_and(|first| first == name));
        tags.next().and_then(|tag| tag.get(1))
    };
    let detail = if payload.kind == calendar::KIND_CALENDAR {
        let listed = payload
            .tags
            .iter()
            .filter(|tag| tag.first().is_some_and(|first| first == "a"))
            .count();
        format!("{listed} event(s) listed")
    } else {
        format!("start_tzid={}", tag("start_tzid").map_or("(omitted)", String::as_str))
    };

    format!(
        "  kind {}  d={:<24} created_at={created_at}  {detail}",
        payload.kind,
        tag("d").map_or("", String::as_str)
    )
}

/// The unsigned event as swentel's `Event::toJson` printed it: its properties in declaration
/// order, `id` and `sig` still empty, no `pubkey` yet.
fn unsigned_json(payload: &Payload, created_at: i64) -> String {
    #[derive(Serialize)]
    struct Unsigned<'a> {
        kind: u32,
        id: &'a str,
        sig: &'a str,
        content: &'a str,
        created_at: i64,
        tags: &'a [Vec<String>],
    }

    php::json::encode(&Unsigned {
        kind: payload.kind,
        id: "",
        sig: "",
        content: &payload.content,
        created_at,
        tags: &payload.tags,
    })
}

/// `usleep((int) round($seconds * 1_000_000))`, where a pause too long for an integer casts to 0.
fn pause_between(seconds: f64) -> Duration {
    let micros = (seconds * 1_000_000.0).round();
    match micros.is_finite() && micros < i64::MAX as f64 {
        true => Duration::from_micros(micros as u64),
        false => Duration::ZERO,
    }
}

/// `rtrim(rtrim(number_format($seconds, 2, '.', ''), '0'), '.')`.
fn seconds(value: f64) -> String {
    let rounded = format!("{:.2}", (value * 100.0).round() / 100.0);

    rounded.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::seconds;

    #[test]
    fn the_pause_prints_like_number_format_without_trailing_zeros() {
        assert_eq!(seconds(2.0), "2");
        assert_eq!(seconds(0.5), "0.5");
        assert_eq!(seconds(0.0), "0");
        assert_eq!(seconds(0.125), "0.13");
        assert_eq!(seconds(10.0), "10");
    }
}
