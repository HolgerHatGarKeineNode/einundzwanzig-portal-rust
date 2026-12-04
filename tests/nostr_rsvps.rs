//! Hybrid RSVP (D12, D12a): the NIP-52 RSVPs `nostr:ingest-rsvps` reads back from relays, and the
//! counts and lists that merge them with the portal's own answers.
//!
//! The fold is checked against tools/nostr-rsvp-oracle, which ran the PHP app's `NostrRsvpFold`
//! over the cases of its own unit tests; the command runs against relays on 127.0.0.1 that answer
//! by NIP-01's filter rules; the rest follows the PHP app's `IngestNostrRsvpsTest` and
//! `NostrRsvpAttendanceTest`. The secrets are the PHP tests' throwaway fixture values.

mod fake_relay;
mod log_capture;

use std::collections::{BTreeMap, HashMap};
use std::future::IntoFuture;
use std::sync::{Arc, LazyLock, Mutex, mpsc};
use std::time::{Duration, Instant};

use app::models::{
    Attendance, City, Meetup, MeetupEvent, MeetupEventNostrRsvp, MeetupEventRsvpTime, NostrRsvpStatus,
    PersonalAccessToken, RsvpStatus, User,
};
use app::nostr::rsvp::{self, Stored, Target};
use fake_relay::{FakeRelay, fixed_key, npub, pubkey, signed_with_tags};
use k256::schnorr::SigningKey;
use laravel::cache;
use laravel::db::{self, Values, col};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::TestCommandResult;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use log_capture::Logs;
use nostr::event::Event as NostrEvent;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const PUBLISHER: u8 = 0x22;
const ATTENDEE: u8 = 0x33;
const OTHER: u8 = 0x44;
const FOREIGN: u8 = 0x55;

// --- The fold, against the PHP fold -----------------------------------------------------------

#[derive(Deserialize)]
struct FoldVectors {
    now: i64,
    publisher: String,
    cases: Vec<FoldCase>,
    referenced_coordinates: CoordinateVector,
}

#[derive(Deserialize)]
struct FoldCase {
    name: String,
    events: Vec<Value>,
    targets: HashMap<String, TargetVector>,
    stored: HashMap<String, StoredVector>,
    max_verifications: usize,
    verified: Vec<String>,
    result: FoldResult,
}

#[derive(Deserialize)]
struct TargetVector {
    meetup_event_id: i64,
    cancelled: bool,
    rsvp_enabled: bool,
    attendees_public: bool,
    in_window: bool,
}

#[derive(Deserialize)]
struct StoredVector {
    nostr_event_id: String,
    d_tag: String,
    rsvp_created_at: i64,
}

#[derive(Deserialize)]
struct FoldResult {
    upserts: Vec<Value>,
    deletions: Vec<Value>,
    dropped: BTreeMap<String, usize>,
    verifications: usize,
    budget_exhausted: bool,
}

#[derive(Deserialize)]
struct CoordinateVector {
    events: Vec<Value>,
    coordinates: Vec<String>,
}

static FOLD: LazyLock<FoldVectors> =
    LazyLock::new(|| serde_json::from_str(include_str!("fixtures/nostr_rsvp_fold_vectors.json")).unwrap());

/// The events as the relay reader takes them off the wire, and how many it could not read.
fn parsed(events: &[Value]) -> (Vec<NostrEvent>, usize) {
    let parsed: Vec<NostrEvent> = events
        .iter()
        .filter_map(|event| serde_json::from_value(event.clone()).ok())
        .collect();
    let unreadable = events.len() - parsed.len();

    (parsed, unreadable)
}

#[test]
fn the_fold_decides_every_case_as_the_php_fold_did() {
    for case in &FOLD.cases {
        let (events, unreadable) = parsed(&case.events);
        let targets: HashMap<String, Target> = case
            .targets
            .iter()
            .map(|(coordinate, target)| {
                let target = Target {
                    meetup_event_id: target.meetup_event_id,
                    cancelled: target.cancelled,
                    rsvp_enabled: target.rsvp_enabled,
                    attendees_public: target.attendees_public,
                    in_window: target.in_window,
                };
                (coordinate.clone(), target)
            })
            .collect();
        let stored: HashMap<String, Stored> = case
            .stored
            .iter()
            .map(|(key, row)| {
                let row = Stored {
                    nostr_event_id: row.nostr_event_id.clone(),
                    d_tag: row.d_tag.clone(),
                    rsvp_created_at: row.rsvp_created_at,
                };
                (key.clone(), row)
            })
            .collect();
        let mut verified = Vec::new();

        let folded = rsvp::fold(
            &events,
            std::slice::from_ref(&FOLD.publisher),
            &targets,
            &stored,
            FOLD.now,
            |event| {
                verified.push(event.id.to_hex());
                event.verify().is_ok()
            },
            case.max_verifications,
        );

        let upserts: Vec<Value> = folded
            .upserts
            .iter()
            .map(|row| {
                json!({
                    "meetup_event_id": row.meetup_event_id,
                    "pubkey": row.pubkey,
                    "nostr_event_id": row.nostr_event_id,
                    "d_tag": row.d_tag,
                    "status": row.status,
                    "rsvp_created_at": row.rsvp_created_at,
                })
            })
            .collect();
        let deletions: Vec<Value> = folded
            .deletions
            .iter()
            .map(|(meetup_event_id, pubkey)| json!({ "meetup_event_id": meetup_event_id, "pubkey": pubkey }))
            .collect();
        let dropped: BTreeMap<String, usize> = folded
            .dropped
            .iter()
            .map(|(reason, count)| ((*reason).to_owned(), *count))
            .collect();
        // The PHP fold drops an event that is not NIP-01's shape as `malformed`; here the reader
        // cannot parse it, so it never reaches the fold.
        let mut expected_dropped = case.result.dropped.clone();
        assert_eq!(
            expected_dropped.remove("malformed").unwrap_or(0),
            unreadable,
            "{}",
            case.name
        );

        assert_eq!(upserts, case.result.upserts, "{}", case.name);
        assert_eq!(deletions, case.result.deletions, "{}", case.name);
        assert_eq!(dropped, expected_dropped, "{}", case.name);
        assert_eq!(verified, case.verified, "{}", case.name);
        assert_eq!(folded.verifications, case.result.verifications, "{}", case.name);
        assert_eq!(folded.budget_exhausted, case.result.budget_exhausted, "{}", case.name);
    }

    assert_eq!(FOLD.cases.len(), 49);
}

#[test]
fn only_publisher_coordinates_are_worth_resolving() {
    let (events, _) = parsed(&FOLD.referenced_coordinates.events);

    assert_eq!(
        rsvp::referenced_coordinates(&events, std::slice::from_ref(&FOLD.publisher)),
        FOLD.referenced_coordinates.coordinates
    );
}

// --- The signature check ----------------------------------------------------------------------

/// Whether the reader keeps the event and the fold's check passes it.
fn accepts(event: &Value) -> bool {
    serde_json::from_value::<NostrEvent>(event.clone()).is_ok_and(|event| event.verify().is_ok())
}

/// The PHP tests' `nak`-signed RSVP whose content holds U+2028.
fn u2028_rsvp() -> Value {
    json!({
        "kind": 31925,
        "id": "a4d7cfab9342955920d8a3fc4b0da1f6bf04e9919300429031a5eaa954b0a813",
        "pubkey": "3c72addb4fdf09af94f0c94d7fe92a386a7e70cf8a1d85916386bb2535c7b1b1",
        "created_at": 1_789_600_000,
        "tags": [
            ["a", "31923:466d7fcae563e5cb09a0d1870bb580344804617879a14949cf22285f1bae3f27:meetup-event-1"],
            ["status", "accepted"],
            ["d", "rsvp-u2028"],
        ],
        "content": "Wir kommen\u{2028}zu zweit",
        "sig": "4b6952666b1785520d90d6fe3a0adb6f4a515ae3e88adf625354878d26fb797a8677e689a5d7af24809df0ded9898c214d6991674abf90a31cd82a5a895b1e54",
    })
}

#[test]
fn the_id_is_the_hash_over_the_short_escapes_nip01_names() {
    let key = fixed_key(ATTENDEE);
    let event = signed_with_tags(&key, 1, 1_789_600_000, &[], "a\u{8}b\u{c}c");
    let pubkey = pubkey(&key);
    let short = hex::encode(Sha256::digest(format!(r#"[0,"{pubkey}",1789600000,1,[],"a\bb\fc"]"#)));
    let six = hex::encode(Sha256::digest(format!(
        r#"[0,"{pubkey}",1789600000,1,[],"a\u0008b\u000cc"]"#
    )));

    assert_eq!(event["id"], short.as_str());
    assert_ne!(event["id"], six.as_str());
    assert!(accepts(&event));

    // The same content as the `nak` build the PHP app measured signed it: an id the content does
    // not bind under NIP-01's rule is not counted.
    let mut foreign = event.clone();
    foreign["id"] = json!("fc9dff1d45e879ac8cecbce1e256809a9473f9da76d9a65a47cdd69bd14cd015");
    foreign["sig"] = json!(
        "271b078ca0e76c3559d06b4c7a59238febed90d4929ef7128efb6ed15d5e11fe09b51d7dadc70675088c06bf446d61abddf13174950c87a5dbd10c2f33d2e8d5"
    );
    assert!(!accepts(&foreign));
}

#[test]
fn line_and_paragraph_separators_go_into_the_id_verbatim() {
    assert!(accepts(&u2028_rsvp()));

    let mut tampered = u2028_rsvp();
    tampered["content"] = json!("Wir kommen zu zweit");
    assert!(!accepts(&tampered));
}

#[test]
fn an_event_not_in_nip01_shape_is_never_counted() {
    let event = signed_with_tags(&fixed_key(ATTENDEE), 1, 1_789_600_000, &[tag("d", "x")], "hi");
    let cases: [(&str, Value); 9] = [
        ("id not hex", json!("z".repeat(64))),
        ("id too short", json!("a".repeat(63))),
        ("sig too short", json!("a".repeat(127))),
        ("created_at as string", json!("1789600000")),
        ("kind as string", json!("1")),
        ("content not a string", json!(42)),
        ("tags not a list", json!({ "d": "x" })),
        ("tag value not a string", json!([["d", 1]])),
        ("tag not an array", json!(["d"])),
    ];
    let fields = [
        "id",
        "id",
        "sig",
        "created_at",
        "kind",
        "content",
        "tags",
        "tags",
        "tags",
    ];

    for ((name, value), field) in cases.into_iter().zip(fields) {
        let mut broken = event.clone();
        broken[field] = value;
        assert!(!accepts(&broken), "{name}");
    }

    // The PHP check refused an uppercase pubkey; the reader here reads hex in either case and the
    // signature still binds the key, so it counts as the lowercase key it is.
    let mut uppercase = event.clone();
    uppercase["pubkey"] = json!(event["pubkey"].as_str().unwrap().to_uppercase());
    let read: NostrEvent = serde_json::from_value(uppercase).unwrap();
    assert!(read.verify().is_ok());
    assert_eq!(read.pubkey.to_hex(), event["pubkey"].as_str().unwrap());
}

// --- nostr:ingest-rsvps -----------------------------------------------------------------------

/// Relays on 127.0.0.1 that answer by the filters, under the PHP tests' publisher key.
struct Rig {
    relays: Vec<FakeRelay>,
}

impl Rig {
    fn new(count: usize) -> Self {
        Self {
            relays: (0..count).map(|_| FakeRelay::matching(Vec::new())).collect(),
        }
    }

    fn app_with_key(&self, publisher_key: &str) -> Application {
        app::testing::configure()
            .with_env("APP_URL", "http://portal.test")
            .with_env("NOSTR_PUBLISHER_NSEC", publisher_key)
            .with_env("NOSTR_RELAYS", self.urls().join(","))
            .create()
    }

    fn app(&self) -> Application {
        self.app_with_key(&hex::encode([PUBLISHER; 32]))
    }

    fn urls(&self) -> Vec<String> {
        self.relays.iter().map(|relay| relay.url.clone()).collect()
    }

    fn relay(&self, index: usize) -> &FakeRelay {
        &self.relays[index]
    }
}

macro_rules! rig {
    ($rig:ident, $app:ident, $count:expr) => {
        static $rig: LazyLock<Rig> = LazyLock::new(|| Rig::new($count));

        fn $app() -> Application {
            $rig.app()
        }
    };
}

const INGEST: &str = "nostr:ingest-rsvps";

/// What the command printed; its status lines go to stderr.
fn output(result: &TestCommandResult) -> String {
    format!("{}{}", result.output(), result.error_output())
}

fn tag(name: &str, value: &str) -> Vec<String> {
    vec![name.to_owned(), value.to_owned()]
}

fn hex_pubkey(key: u8) -> String {
    pubkey(&fixed_key(key))
}

fn npub_of(key: u8) -> String {
    npub(&fixed_key(key))
}

fn coordinate(meetup_event_id: i64) -> String {
    coordinate_under(PUBLISHER, meetup_event_id)
}

fn coordinate_under(publisher: u8, meetup_event_id: i64) -> String {
    format!("31923:{}:meetup-event-{meetup_event_id}", hex_pubkey(publisher))
}

fn unix() -> i64 {
    laravel::now().timestamp().as_second()
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

fn rsvp_to(coordinate: &str, key: u8, d_tag: &str, status: &str, created_at: i64) -> Value {
    signed_with_tags(
        &fixed_key(key),
        31925,
        created_at,
        &[tag("a", coordinate), tag("d", d_tag), tag("status", status)],
        "",
    )
}

/// An RSVP of the attendee key under `d` = `rsvp-1`, the PHP fixture's default.
fn rsvp(event: &MeetupEvent, status: &str, created_at: i64) -> Value {
    rsvp_to(&coordinate(event.id), ATTENDEE, "rsvp-1", status, created_at)
}

fn deletion(key: u8, tags: &[Vec<String>], created_at: i64) -> Value {
    let mut tags = tags.to_vec();
    tags.push(tag("k", "31925"));

    signed_with_tags(&fixed_key(key), 5, created_at, &tags, "")
}

/// The pubkey of a key derived from `index`, for tables of many distinct, valid keys.
fn nth_pubkey(index: usize) -> String {
    let secret: [u8; 32] = Sha256::digest(index.to_le_bytes()).into();

    pubkey(&SigningKey::from_slice(&secret).unwrap())
}

async fn city() -> laravel::Result<City> {
    City::factory().create().await
}

/// A meetup event published under the publisher key, three days ahead, with one portal attendee.
async fn published_event(city: &City, rsvp_enabled: bool, attendees_public: bool) -> laravel::Result<MeetupEvent> {
    let meetup = create!(Meetup::factory() { city, rsvp_enabled, attendees_public }).await?;
    let event = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(3.days()).timestamp(),
        attendees: json!(["id_999|Portal Pleb"]),
        might_attendees: json!([]),
    })
    .await?;
    set_coordinate(event.id, &coordinate(event.id)).await?;

    MeetupEvent::find_or_fail(event.id).await
}

async fn set_coordinate(meetup_event_id: i64, coordinate: &str) -> laravel::Result<()> {
    db::table("meetup_events")
        .filter(col("id").eq(meetup_event_id))
        .update(Values::new().set("nostr_coordinate", coordinate))
        .await?;

    Ok(())
}

fn cursor_key(relay_url: &str) -> String {
    format!(
        "nostr:ingest-rsvps:cursor:{}",
        hex::encode(Sha256::digest(relay_url.as_bytes()))
    )
}

async fn cursor(relay_url: &str) -> laravel::Result<Option<Value>> {
    cache::get(&cursor_key(relay_url)).await
}

async fn stored_rows() -> laravel::Result<Vec<MeetupEventNostrRsvp>> {
    MeetupEventNostrRsvp::query()
        .order_by(MeetupEventNostrRsvp::status)
        .get()
        .await
}

async fn listed(app: &Application, meetup_event_id: i64) -> Value {
    let list = app.get("/api/meetup-events").await.assert_ok().json();

    list.as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == meetup_event_id)
        .cloned()
        .unwrap()
}

/// The `#a` values a subscription asked for, per filter.
fn coordinate_chunks(filters: &[Value]) -> Vec<Vec<String>> {
    filters
        .iter()
        .filter_map(|filter| filter["#a"].as_array())
        .map(|chunk| chunk.iter().map(|value| value.as_str().unwrap().to_owned()).collect())
        .collect()
}

/// The authors of the kind 5 filters of a subscription.
fn deletion_authors(filters: &[Value]) -> Vec<String> {
    filters
        .iter()
        .filter(|filter| filter["kinds"] == json!([5]))
        .flat_map(|filter| filter["authors"].as_array().cloned().unwrap_or_default())
        .map(|author| author.as_str().unwrap().to_owned())
        .collect()
}

rig!(STORES, stores_app, 2);

#[laravel::test(app = stores_app)]
async fn a_valid_rsvp_is_stored_and_linked_to_the_account_that_owns_the_key(app: Application) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    let linked = create!(User::factory() { nostr: npub_of(ATTENDEE) }).await?;
    let mine = rsvp(&event, "accepted", unix() - 60);
    let stranger = rsvp_to(&coordinate(event.id), OTHER, "rsvp-1", "tentative", unix() - 60);
    STORES.relay(0).hold(vec![mine.clone(), stranger.clone()]);
    STORES.relay(1).hold(vec![mine.clone()]);

    app.command(INGEST).await.assert_successful();

    let rows: Vec<(i64, String, String, NostrRsvpStatus, Option<i64>)> = stored_rows()
        .await?
        .into_iter()
        .map(|row| {
            (
                row.meetup_event_id,
                row.pubkey,
                row.nostr_event_id,
                row.status,
                row.user_id,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                event.id,
                hex_pubkey(ATTENDEE),
                mine["id"].as_str().unwrap().to_owned(),
                NostrRsvpStatus::Accepted,
                Some(linked.id),
            ),
            (
                event.id,
                hex_pubkey(OTHER),
                stranger["id"].as_str().unwrap().to_owned(),
                NostrRsvpStatus::Tentative,
                None,
            ),
        ]
    );

    Ok(())
}

rig!(UNTOUCHED, untouched_app, 1);

#[laravel::test(app = untouched_app)]
async fn the_attendee_json_of_the_event_is_never_written(app: Application) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    UNTOUCHED.relay(0).hold(vec![rsvp(&event, "accepted", unix() - 60)]);

    app.command(INGEST).await.assert_successful();

    let after = MeetupEvent::find_or_fail(event.id).await?;
    assert_eq!(MeetupEventNostrRsvp::query().count().await?, 1);
    assert_eq!(
        (after.attendees, after.might_attendees, after.updated_at),
        (event.attendees, event.might_attendees, event.updated_at)
    );

    Ok(())
}

rig!(NO_EOSE, no_eose_app, 2);

#[laravel::test(app = no_eose_app)]
async fn no_count_changes_and_no_cursor_moves_when_no_relay_confirms_its_eose(app: Application) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    let stored = create!(MeetupEventNostrRsvp::factory() { meetup_event: &event }).await?;
    let urls = NO_EOSE.urls();
    let before = json!({ "last_ok": unix() - 300, "last_full": unix() - 1200 });
    cache::put(&cursor_key(&urls[0]), before.clone(), 1.day()).await?;
    let counts_before = listed(&app, event.id).await;
    for relay in &NO_EOSE.relays {
        relay.hold(vec![rsvp(&event, "declined", unix() - 60)]);
        relay.hang_up_from(Some(0));
    }

    let result = app.command(INGEST).await;

    result.assert_failed();
    assert!(output(&result).contains("No relay answered completely; nothing was changed."));
    let counts_after = listed(&app, event.id).await;
    assert_eq!(
        (&counts_after["attendees"], &counts_after["nostr_attendees"]),
        (&counts_before["attendees"], &counts_before["nostr_attendees"])
    );
    assert_eq!(counts_after["nostr_attendees"], 1);
    let rows = MeetupEventNostrRsvp::query().get().await?;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (&rows[0].nostr_event_id, rows[0].status, rows[0].updated_at),
        (&stored.nostr_event_id, stored.status, stored.updated_at)
    );
    assert_eq!(cursor(&urls[0]).await?, Some(before));
    assert_eq!(cursor(&urls[1]).await?, None);

    Ok(())
}

rig!(PARTIAL, partial_app, 2);

#[laravel::test(app = partial_app)]
async fn only_the_relays_that_answered_completely_count_and_move_their_cursors(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();
    let event = published_event(&city().await?, true, true).await?;
    let only_on_the_broken_relay = rsvp(&event, "accepted", unix() - 60);
    let on_the_good_relay = rsvp_to(&coordinate(event.id), OTHER, "rsvp-1", "tentative", unix() - 60);
    PARTIAL.relay(0).hold(vec![only_on_the_broken_relay]);
    PARTIAL.relay(0).hang_up_from(Some(0));
    PARTIAL.relay(1).hold(vec![on_the_good_relay.clone()]);
    let logs = Logs::capture();

    let result = app.command(INGEST).await;

    result.assert_successful();
    let ids: Vec<String> = stored_rows().await?.into_iter().map(|row| row.nostr_event_id).collect();
    assert_eq!(ids, [on_the_good_relay["id"].as_str().unwrap()]);
    let urls = PARTIAL.urls();
    assert_eq!(cursor(&urls[0]).await?, None);
    assert_eq!(
        cursor(&urls[1]).await?,
        Some(json!({ "last_ok": unix(), "last_full": unix(), "deletion_offset": 0 }))
    );
    let unknown = logs
        .0
        .warned("nostr:ingest-rsvps: relay answer unknown, its events and cursor are left untouched");
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].field("relay"), Some(urls[0].as_str()));
    assert_eq!(unknown[0].field("failure"), Some("no EOSE for subscription"));

    Ok(())
}

rig!(INCREMENTAL, incremental_app, 1);

#[laravel::test(app = incremental_app)]
async fn it_reads_from_the_cursor_minus_an_hour_and_in_full_once_an_hour(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    published_event(&city().await?, true, true).await?;

    let first_run = unix();
    app.command(INGEST).await.assert_successful();
    app.travel(5.minutes());
    app.command(INGEST).await.assert_successful();
    app.travel(56.minutes());
    app.command(INGEST).await.assert_successful();

    let since: Vec<Vec<Value>> = INCREMENTAL
        .relay(0)
        .requests()
        .iter()
        .map(|filters| filters.iter().map(|filter| filter["since"].clone()).collect())
        .collect();
    assert_eq!(
        since,
        [vec![Value::Null], vec![json!(first_run - 3600)], vec![Value::Null]]
    );

    Ok(())
}

rig!(CHUNKS, chunks_app, 1);

#[laravel::test(app = chunks_app)]
async fn it_asks_for_the_published_coordinates_in_chunks_of_twenty_and_nothing_out_of_scope(
    app: Application,
) -> laravel::Result<()> {
    let city = city().await?;
    let mut in_scope = Vec::new();
    for _ in 0..21 {
        in_scope.push(coordinate(published_event(&city, true, true).await?.id));
    }
    published_event(&city, true, false).await?;
    published_event(&city, false, true).await?;
    let cancelled = published_event(&city, true, true).await?;
    db::table("meetup_events")
        .filter(col("id").eq(cancelled.id))
        .update(Values::new().set("cancelled_at", laravel::now().timestamp()))
        .await?;
    let past = published_event(&city, true, true).await?;
    db::table("meetup_events")
        .filter(col("id").eq(past.id))
        .update(Values::new().set("start", laravel::now().minus(2.days()).timestamp()))
        .await?;
    create!(MeetupEvent::factory() { start: laravel::now().plus(1.day()).timestamp() }).await?;
    // Published under a key that is not the configured one, as after a key rotation.
    let rotated = published_event(&city, true, true).await?;
    set_coordinate(rotated.id, &coordinate_under(FOREIGN, rotated.id)).await?;

    app.command(INGEST).await.assert_successful();

    let requests = CHUNKS.relay(0).requests();
    assert_eq!(requests.len(), 1);
    let chunks = coordinate_chunks(&requests[0]);
    assert_eq!(chunks.iter().map(Vec::len).collect::<Vec<_>>(), [20, 1]);
    let mut asked: Vec<String> = chunks.into_iter().flatten().collect();
    asked.sort();
    in_scope.sort();
    assert_eq!(asked, in_scope);
    assert!(requests[0].iter().all(|filter| filter.get("#p").is_none()));

    Ok(())
}

rig!(NOTHING, nothing_app, 1);

#[laravel::test(app = nothing_app)]
async fn no_socket_is_opened_when_no_published_event_accepts_rsvps(app: Application) -> laravel::Result<()> {
    published_event(&city().await?, true, false).await?;

    let result = app.command(INGEST).await;

    result.assert_successful();
    assert!(output(&result).contains("No published upcoming meetup event accepts Nostr RSVPs."));
    assert!(NOTHING.relay(0).frames().is_empty());

    Ok(())
}

rig!(HIDDEN, hidden_app, 2);

#[laravel::test(app = hidden_app)]
async fn an_rsvp_to_an_event_whose_attendees_are_hidden_is_dropped_with_its_reason(
    app: Application,
) -> laravel::Result<()> {
    let city = city().await?;
    let hidden = published_event(&city, true, false).await?;
    published_event(&city, true, true).await?;
    // Nobody asks for it; the relay pushes it anyway.
    HIDDEN.relay(0).push_once(vec![rsvp(&hidden, "accepted", unix() - 60)]);
    let logs = Logs::capture();

    let result = app.command(INGEST).await;

    result.assert_successful();
    assert!(output(&result).contains("Dropped 1 × attendees_not_public"));
    assert_eq!(MeetupEventNostrRsvp::query().count().await?, 0);
    let finished = logs.0.logged("nostr:ingest-rsvps finished");
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].field("dropped"), Some(r#"{"attendees_not_public":1}"#));

    Ok(())
}

rig!(WITHDRAWN, withdrawn_app, 1);

#[laravel::test(app = withdrawn_app)]
async fn a_stored_rsvp_its_author_deleted_is_removed_found_by_the_author_filter(
    app: Application,
) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    let answer = rsvp(&event, "accepted", unix() - 3600);
    WITHDRAWN.relay(0).hold(vec![answer.clone()]);
    app.command(INGEST).await.assert_successful();
    assert_eq!(MeetupEventNostrRsvp::query().count().await?, 1);

    app.travel(5.minutes());
    let withdrawal = deletion(ATTENDEE, &[tag("e", answer["id"].as_str().unwrap())], unix());
    WITHDRAWN.relay(0).hold(vec![answer, withdrawal]);
    app.command(INGEST).await.assert_successful();

    assert_eq!(MeetupEventNostrRsvp::query().count().await?, 0);
    let requests = WITHDRAWN.relay(0).requests();
    // The first run asked a second time for the new key's deletions; the second asked once.
    assert_eq!(requests.len(), 3);
    assert_eq!(deletion_authors(&requests[2]), [hex_pubkey(ATTENDEE)]);

    Ok(())
}

rig!(NEW_KEY, new_key_app, 1);

#[laravel::test(app = new_key_app)]
async fn the_deletions_of_a_key_never_stored_are_asked_for_in_a_second_read(app: Application) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    let answer = rsvp(&event, "accepted", unix() - 600);
    let withdrawal = deletion(ATTENDEE, &[tag("e", answer["id"].as_str().unwrap())], unix() - 60);
    NEW_KEY.relay(0).hold(vec![answer, withdrawal]);

    app.command(INGEST).await.assert_successful();

    assert_eq!(MeetupEventNostrRsvp::query().count().await?, 0);
    let requests = NEW_KEY.relay(0).requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1],
        [json!({ "kinds": [5], "authors": [hex_pubkey(ATTENDEE)], "limit": 500 })]
    );

    Ok(())
}

rig!(SECOND_READ, second_read_app, 1);

#[laravel::test(app = second_read_app)]
async fn the_relay_is_unknown_when_the_second_read_gets_no_eose(app: Application) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    SECOND_READ.relay(0).hold(vec![rsvp(&event, "accepted", unix() - 600)]);
    SECOND_READ.relay(0).hang_up_from(Some(1));

    app.command(INGEST).await.assert_failed();

    assert_eq!(MeetupEventNostrRsvp::query().count().await?, 0);
    assert_eq!(SECOND_READ.relay(0).requests().len(), 2);
    assert_eq!(cursor(&SECOND_READ.urls()[0]).await?, None);

    Ok(())
}

rig!(RELINK, relink_app, 1);

#[laravel::test(app = relink_app)]
async fn stored_rsvps_follow_the_account_that_links_the_key_without_touching_updated_at(
    app: Application,
) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    let stored_at = at(unix() - 86_400);
    let row = create!(MeetupEventNostrRsvp::factory() {
        meetup_event: &event,
        pubkey: hex_pubkey(ATTENDEE),
        updated_at: Some(stored_at),
    })
    .await?;
    let older = create!(User::factory() { nostr: npub_of(ATTENDEE) }).await?;
    create!(User::factory() { nostr: npub_of(ATTENDEE) }).await?;

    app.command(INGEST).await.assert_successful();

    let linked = MeetupEventNostrRsvp::find_or_fail(row.id).await?;
    assert_eq!((linked.user_id, linked.updated_at), (Some(older.id), Some(stored_at)));

    db::table("users")
        .filter(col("nostr").eq(npub_of(ATTENDEE)))
        .update(Values::new().set("nostr", Option::<String>::None))
        .await?;
    app.command(INGEST).await.assert_successful();

    assert_eq!(MeetupEventNostrRsvp::find_or_fail(row.id).await?.user_id, None);

    Ok(())
}

static KEYLESS: LazyLock<Rig> = LazyLock::new(|| Rig::new(1));

fn keyless_app() -> Application {
    KEYLESS.app_with_key("")
}

#[laravel::test(app = keyless_app)]
async fn without_a_publisher_key_it_fails_and_reads_nothing(app: Application) -> laravel::Result<()> {
    published_event(&city().await?, true, true).await?;

    let result = app.command(INGEST).await;

    result.assert_failed();
    assert!(output(&result).contains("NOSTR_PUBLISHER_NSEC ist nicht gesetzt oder ungültig."));
    assert!(KEYLESS.relay(0).frames().is_empty());

    Ok(())
}

rig!(CAP, cap_app, 1);

#[laravel::test(app = cap_app)]
async fn unlinked_rsvps_over_the_per_event_cap_are_refused_and_reported_once(app: Application) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    MeetupEventNostrRsvp::factory()
        .count(200)
        .recycle(&event)
        .create()
        .await?;
    let stranger = rsvp_to(&coordinate(event.id), OTHER, "rsvp-1", "accepted", unix() - 60);
    let member = rsvp(&event, "accepted", unix() - 60);
    create!(User::factory() { nostr: npub_of(ATTENDEE) }).await?;
    CAP.relay(0).hold(vec![stranger, member]);
    let logs = Logs::capture();

    app.command(INGEST).await.assert_successful();

    let stored_by = async |key: u8| {
        MeetupEventNostrRsvp::query()
            .filter(MeetupEventNostrRsvp::pubkey.eq(hex_pubkey(key)))
            .count()
            .await
    };
    assert_eq!(stored_by(OTHER).await?, 0);
    // A key that belongs to an account is never refused: the cap is about strangers.
    assert_eq!(stored_by(ATTENDEE).await?, 1);
    let event = MeetupEvent::find_or_fail(event.id).await?;
    assert_eq!(Attendance::of(&event).await?.nostr_attendees(), 200);
    let refused = logs
        .0
        .warned("nostr:ingest-rsvps: refused unlinked RSVPs over the per-event cap");
    assert_eq!(refused.len(), 1);
    assert_eq!(
        refused[0].field("per_meetup_event"),
        Some(format!(r#"{{"{}":1}}"#, event.id).as_str())
    );

    Ok(())
}

rig!(AT_CAP, at_cap_app, 1);

#[laravel::test(app = at_cap_app)]
async fn an_existing_unlinked_rsvp_stays_up_to_date_at_the_cap(app: Application) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    MeetupEventNostrRsvp::factory()
        .count(199)
        .recycle(&event)
        .create()
        .await?;
    let first = rsvp(&event, "accepted", unix() - 3600);
    AT_CAP.relay(0).hold(vec![first.clone()]);
    app.command(INGEST).await.assert_successful();

    app.travel(5.minutes());
    let changed = rsvp_to(&coordinate(event.id), ATTENDEE, "later", "declined", unix());
    AT_CAP.relay(0).hold(vec![first, changed.clone()]);
    app.command(INGEST).await.assert_successful();

    let rows = MeetupEventNostrRsvp::query()
        .filter(MeetupEventNostrRsvp::pubkey.eq(hex_pubkey(ATTENDEE)))
        .get()
        .await?;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].nostr_event_id.as_str(), rows[0].status),
        (changed["id"].as_str().unwrap(), NostrRsvpStatus::Declined)
    );

    Ok(())
}

rig!(BLOCKS, blocks_app, 1);

#[laravel::test(app = blocks_app)]
async fn the_deletions_of_one_block_of_stored_keys_are_asked_for_per_run_and_the_next_block_after(
    app: Application,
) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    MeetupEventNostrRsvp::factory()
        .count(525)
        .recycle(&event)
        .sequence(|rsvp, _, index| rsvp.pubkey(nth_pubkey(index)))
        .create()
        .await?;

    app.command(INGEST).await.assert_successful();
    app.travel(5.minutes());
    app.command(INGEST).await.assert_successful();

    let requests = BLOCKS.relay(0).requests();
    assert_eq!(requests.len(), 2);
    let (first, second) = (deletion_authors(&requests[0]), deletion_authors(&requests[1]));
    assert_eq!((first.len(), second.len()), (500, 25));
    assert!(first.iter().all(|author| !second.contains(author)));
    let mut all: Vec<String> = first.into_iter().chain(second).collect();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 525);

    Ok(())
}

rig!(OUT_OF_TIME, out_of_time_app, 2);

#[laravel::test(app = out_of_time_app)]
async fn it_stops_when_its_wall_clock_budget_is_spent_and_advances_no_cursor(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let event = published_event(&city().await?, true, true).await?;
    let answer = rsvp(&event, "accepted", unix() - 60);
    for relay in &OUT_OF_TIME.relays {
        relay.hold(vec![answer.clone()]);
        let app = app.clone();
        relay.on_req(move || {
            app.travel(241.seconds());
        });
    }

    let result = app.command(INGEST).await;

    result.assert_failed();
    assert!(output(&result).contains("Run incomplete (budget spent) — no cursor was advanced."));
    assert!(!OUT_OF_TIME.relay(0).requests().is_empty());
    assert!(OUT_OF_TIME.relay(1).requests().is_empty());
    for url in OUT_OF_TIME.urls() {
        assert_eq!(cursor(&url).await?, None);
    }
    // What it did read is stored: the budget bounds the run, it does not throw proven work away.
    assert_eq!(MeetupEventNostrRsvp::query().count().await?, 1);

    Ok(())
}

rig!(TRICKLE, trickle_app, 1);

#[laravel::test(app = trickle_app)]
async fn a_relay_that_keeps_sending_is_read_past_the_timeout_it_never_falls_silent_for(
    app: Application,
) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    let answers: Vec<Value> = [ATTENDEE, OTHER, FOREIGN]
        .into_iter()
        .map(|key| rsvp_to(&coordinate(event.id), key, "rsvp-1", "accepted", unix() - 60))
        .collect();
    TRICKLE.relay(0).hold(answers);
    // Three events and the EOSE, one frame every four seconds: sixteen in all, never fifteen silent.
    TRICKLE.relay(0).pace(Duration::from_secs(4));
    let started = Instant::now();

    app.command(INGEST).await.assert_successful();

    assert!(started.elapsed() > Duration::from_secs(15));
    assert_eq!(stored_rows().await?.len(), 3);
    assert!(cursor(&TRICKLE.urls()[0]).await?.is_some());

    Ok(())
}

rig!(OVERLAP, overlap_app, 1);

/// The PHP schedule's `withoutOverlapping()->expiresAt(10)`, through `schedule:run` itself.
#[laravel::test(app = overlap_app)]
async fn a_scheduled_ingest_waits_for_the_run_holding_its_lock_but_no_longer_than_ten_minutes(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(at(1_796_904_300)); // 2026-12-10 12:05:00 UTC
    published_event(&city().await?, true, true).await?;
    let relay = OVERLAP.relay(0);
    let (release, held) = mpsc::channel::<()>();
    let held = Mutex::new(Some(held));
    // Only the first REQ waits; the guard is dropped first, or every later REQ would queue behind it.
    relay.on_req(move || {
        let first = held.lock().unwrap().take();
        if let Some(held) = first {
            let _ = held.recv_timeout(Duration::from_secs(30));
        }
    });
    let ingest_reads = || {
        relay
            .requests()
            .iter()
            .filter(|filters| filters.iter().any(|filter| filter["kinds"] == json!([31925])))
            .count()
    };

    let (_, after_expiry) = tokio::join!(app.command("schedule:run").into_future(), async {
        tokio::time::timeout(Duration::from_secs(10), async {
            while ingest_reads() == 0 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the first run reads");

        // The held read gives up after 15 s of silence, so these runs must end well inside that.
        app.command("schedule:run").await;
        assert_eq!(ingest_reads(), 1, "a second run in the same minute");
        app.travel(5.minutes());
        app.command("schedule:run").await;
        assert_eq!(ingest_reads(), 1, "five minutes on, the lock still holds");
        app.travel(5.minutes());
        app.command("schedule:run").await;
        let after_expiry = ingest_reads();
        release.send(()).unwrap();
        after_expiry
    });

    assert!(after_expiry > 1, "ten minutes on, the lock has expired");

    Ok(())
}

rig!(PRIMARY_KEY, primary_key_app, 1);

#[laravel::test(app = primary_key_app)]
async fn a_coordinate_is_resolved_over_the_primary_key_never_over_the_coordinate_column(
    app: Application,
) -> laravel::Result<()> {
    let event = published_event(&city().await?, true, true).await?;
    let answer = rsvp(&event, "accepted", unix() - 60);
    let overlong = format!("31923:{}:meetup-event-{}", hex_pubkey(PUBLISHER), "9".repeat(40));
    let stranger = rsvp_to(&overlong, OTHER, "rsvp-1", "accepted", unix() - 60);
    PRIMARY_KEY.relay(0).hold(vec![answer.clone()]);
    // Nobody asks for the overlong coordinate; the relay pushes it anyway.
    PRIMARY_KEY.relay(0).push_once(vec![stranger]);
    let lookups = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&lookups);
    db::listen(move |query| {
        let sql = query.sql.to_lowercase();
        let filtered = sql.split_once(" where ").map_or("", |(_, filter)| filter);
        if [
            "\"nostr_coordinate\" =",
            "\"nostr_coordinate\" in",
            "\"nostr_coordinate\" like",
        ]
        .iter()
        .any(|lookup| filtered.contains(lookup))
        {
            seen.lock().unwrap().push(query.sql.clone());
        }
    });

    let result = app.command(INGEST).await;

    result.assert_successful();
    assert!(output(&result).contains("Dropped 1 × unknown_event"));
    assert_eq!(*lookups.lock().unwrap(), Vec::<String>::new());
    let ids: Vec<String> = stored_rows().await?.into_iter().map(|row| row.nostr_event_id).collect();
    assert_eq!(ids, [answer["id"].as_str().unwrap()]);

    Ok(())
}

// --- Counting Nostr RSVPs next to portal answers ----------------------------------------------

/// A bearer header value of a fresh token of `user`.
async fn token(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

/// The PHP test's setting: a meetup taking answers, an event three days ahead with one portal
/// attendee.
async fn franken(attendees_public: bool) -> laravel::Result<(Meetup, MeetupEvent)> {
    let meetup = create!(Meetup::factory() { slug: "franken", rsvp_enabled: true, attendees_public }).await?;
    let event = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(3.days()).timestamp(),
        attendees: json!(["id_999|Portal Pleb"]),
        might_attendees: json!([]),
    })
    .await?;

    Ok((meetup, event))
}

/// A stored Nostr RSVP as the ingest leaves it: `updated_at` is when the portal stored it.
async fn stored_rsvp(
    event: &MeetupEvent,
    status: NostrRsvpStatus,
    created_at: i64,
    linked_to: Option<&User>,
    stored_at: Option<i64>,
) -> laravel::Result<MeetupEventNostrRsvp> {
    create!(MeetupEventNostrRsvp::factory() {
        meetup_event: event,
        status,
        rsvp_created_at: created_at,
        user_id: linked_to.map(|user| user.id),
        updated_at: Some(at(stored_at.unwrap_or(created_at))),
    })
    .await
}

async fn portal_answered_at(event: &MeetupEvent, user: &User, second: i64) -> laravel::Result<()> {
    create!(MeetupEventRsvpTime {
        meetup_event_id: event.id,
        user_id: user.id,
        answered_at: at(second),
    })
    .await?;

    Ok(())
}

async fn set_lists(event: &MeetupEvent, attendees: Value, might_attendees: Value) -> laravel::Result<MeetupEvent> {
    db::table("meetup_events")
        .filter(col("id").eq(event.id))
        .update(
            Values::new()
                .set("attendees", attendees)
                .set("might_attendees", might_attendees),
        )
        .await?;

    MeetupEvent::find_or_fail(event.id).await
}

async fn status_for(event: &MeetupEvent, user: &User) -> laravel::Result<RsvpStatus> {
    let event = MeetupEvent::find_or_fail(event.id).await?;

    Ok(Attendance::of(&event).await?.status_for(user.id))
}

fn rsvp_api(event: &MeetupEvent) -> String {
    format!("/api/meetup-events/{}/rsvp", event.id)
}

fn hours_ago(hours: i64) -> i64 {
    unix() - hours * 3600
}

#[laravel::test]
async fn a_linked_rsvp_is_the_users_answer_and_an_unlinked_one_is_counted_apart_without_its_name(
    app: Application,
) -> laravel::Result<()> {
    let (_, event) = franken(true).await?;
    let linked = create!(User::factory() { name: "Linked Larissa" }).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, hours_ago(1), Some(&linked), None).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, hours_ago(1), None, None).await?;
    stored_rsvp(&event, NostrRsvpStatus::Tentative, hours_ago(1), None, None).await?;
    stored_rsvp(&event, NostrRsvpStatus::Declined, hours_ago(1), None, None).await?;

    let row = listed(&app, event.id).await;
    assert_eq!(
        [
            &row["attendees"],
            &row["might_attendees"],
            &row["nostr_attendees"],
            &row["nostr_might_attendees"]
        ],
        [&json!(2), &json!(0), &json!(1), &json!(1)]
    );

    let viewer = User::factory().create().await?;
    app.get(rsvp_api(&event))
        .token(token(&viewer).await?)
        .await
        .assert_ok()
        .assert_exact_json(json!({
            "status": "none",
            "attendees": 2,
            "might_attendees": 0,
            "attendee_names": ["Portal Pleb", "Linked Larissa"],
            "nostr_attendees": 1,
            "nostr_might_attendees": 1,
        }));

    Ok(())
}

#[laravel::test]
async fn the_newer_of_the_two_answers_of_a_linked_user_wins(app: Application) -> laravel::Result<()> {
    let (_, event) = franken(true).await?;
    for (newer, expected) in [
        (
            "portal",
            json!({ "status": "maybe", "attendees": 1, "might_attendees": 1 }),
        ),
        (
            "nostr",
            json!({ "status": "none", "attendees": 1, "might_attendees": 0 }),
        ),
    ] {
        let user = create!(User::factory() { name: "Two Channels" }).await?;
        let event = set_lists(
            &event,
            json!(["id_999|Portal Pleb"]),
            json!([format!("id_{}|Two Channels", user.id)]),
        )
        .await?;
        MeetupEventNostrRsvp::query().delete().await?;
        let (old, new) = (hours_ago(2), hours_ago(1));
        portal_answered_at(&event, &user, if newer == "portal" { new } else { old }).await?;
        stored_rsvp(
            &event,
            NostrRsvpStatus::Declined,
            if newer == "nostr" { new } else { old },
            Some(&user),
            None,
        )
        .await?;

        app.get(rsvp_api(&event))
            .token(token(&user).await?)
            .await
            .assert_ok()
            .assert_json(expected);
    }

    Ok(())
}

#[laravel::test]
async fn the_portal_answer_wins_an_exact_tie(_app: Application) -> laravel::Result<()> {
    let (_, event) = franken(true).await?;
    let user = User::factory().create().await?;
    let event = set_lists(
        &event,
        json!(["id_999|Portal Pleb"]),
        json!([format!("id_{}|Tie", user.id)]),
    )
    .await?;
    let moment = hours_ago(1);
    portal_answered_at(&event, &user, moment).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, moment, Some(&user), None).await?;

    assert_eq!(status_for(&event, &user).await?, RsvpStatus::Maybe);

    Ok(())
}

#[laravel::test]
async fn a_nostr_answer_does_not_overrule_a_portal_answer_of_unknown_age(app: Application) -> laravel::Result<()> {
    let (_, event) = franken(true).await?;
    let user = User::factory().create().await?;
    let event = set_lists(
        &event,
        json!(["id_999|Portal Pleb", format!("id_{}|Legacy", user.id)]),
        json!([]),
    )
    .await?;
    stored_rsvp(
        &event,
        NostrRsvpStatus::Declined,
        unix() - 365 * 86_400,
        Some(&user),
        None,
    )
    .await?;

    assert_eq!(listed(&app, event.id).await["attendees"], 2);
    assert_eq!(status_for(&event, &user).await?, RsvpStatus::Attending);

    Ok(())
}

#[laravel::test]
async fn a_nostr_answer_stands_when_the_account_never_answered_in_the_portal(app: Application) -> laravel::Result<()> {
    let (_, event) = franken(true).await?;
    let user = create!(User::factory() { name: "Only Nostr" }).await?;
    stored_rsvp(
        &event,
        NostrRsvpStatus::Accepted,
        unix() - 365 * 86_400,
        Some(&user),
        None,
    )
    .await?;

    assert_eq!(listed(&app, event.id).await["attendees"], 2);
    assert_eq!(status_for(&event, &user).await?, RsvpStatus::Attending);

    Ok(())
}

#[laravel::test]
async fn a_rest_answer_is_stamped_and_then_outranks_the_older_nostr_answer(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (_, event) = franken(true).await?;
    let user = create!(User::factory() { name: "Rest Rita" }).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, unix() - 600, Some(&user), None).await?;
    let bearer = token(&user).await?;

    app.get(rsvp_api(&event))
        .token(bearer.clone())
        .await
        .assert_json(json!({ "status": "attending", "attendees": 2 }));
    app.post(rsvp_api(&event))
        .token(bearer)
        .json(json!({ "status": "maybe" }))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "maybe", "attendees": 1, "might_attendees": 1 }));

    let event = MeetupEvent::find_or_fail(event.id).await?;
    assert_eq!(
        event.might_attendees,
        Some(json!([format!("id_{}|Rest Rita", user.id)]))
    );
    let times = MeetupEventRsvpTime::query()
        .filter(MeetupEventRsvpTime::user_id.eq(user.id))
        .get()
        .await?;
    assert_eq!(times.len(), 1);
    assert_eq!(times[0].answered_at.as_second(), unix());

    Ok(())
}

#[laravel::test]
async fn a_nostr_answer_dated_into_the_future_does_not_outrank_a_later_portal_answer(
    app: Application,
) -> laravel::Result<()> {
    let (_, event) = franken(true).await?;
    let user = User::factory().create().await?;
    // Stored a minute ago, signed by a clock running 13 minutes fast, inside the accepted skew.
    stored_rsvp(
        &event,
        NostrRsvpStatus::Accepted,
        unix() + 720,
        Some(&user),
        Some(unix() - 60),
    )
    .await?;

    app.post(rsvp_api(&event))
        .token(token(&user).await?)
        .json(json!({ "status": "none" }))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "none", "attendees": 1 }));

    Ok(())
}

#[laravel::test]
async fn every_nostr_count_is_hidden_where_the_attendee_list_is_not_public(app: Application) -> laravel::Result<()> {
    let (meetup, event) = franken(false).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, hours_ago(1), None, None).await?;

    let row = listed(&app, event.id).await;
    assert_eq!(
        (&row["nostr_attendees"], &row["nostr_might_attendees"]),
        (&Value::Null, &Value::Null)
    );
    let viewer = User::factory().create().await?;
    app.get(rsvp_api(&event))
        .token(token(&viewer).await?)
        .await
        .assert_json(json!({ "nostr_attendees": null, "nostr_might_attendees": null }));
    let leader = User::factory().create().await?;
    meetup.leaders().attach(&leader).await?;
    app.get(rsvp_api(&event))
        .token(token(&leader).await?)
        .await
        .assert_json(json!({ "nostr_attendees": 1, "nostr_might_attendees": 0 }));

    Ok(())
}

#[laravel::test]
async fn the_next_event_of_the_public_meetup_list_carries_the_nostr_counts(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("verein.einundzwanzig.space/*", 503);
    let (meetup, event) = franken(true).await?;
    stored_rsvp(&event, NostrRsvpStatus::Tentative, hours_ago(1), None, None).await?;

    let list = app.get("/api/meetups").await.assert_ok().json();
    let row = list
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == meetup.id)
        .unwrap();
    let next = &row["next_event"];
    assert_eq!(
        [
            &next["attendees"],
            &next["might_attendees"],
            &next["nostr_attendees"],
            &next["nostr_might_attendees"]
        ],
        [&json!(1), &json!(0), &json!(0), &json!(1)]
    );

    Ok(())
}

/// Every query that loads rows of the two RSVP tables, the work a stranger could grow by
/// publishing more events; counting queries are not loads.
fn rsvp_row_loads() -> Arc<Mutex<Vec<String>>> {
    let loads = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&loads);
    db::listen(move |query| {
        let sql = query.sql.to_lowercase();
        if sql.starts_with("select")
            && !sql.contains("count(")
            && (sql.contains("from \"meetup_event_nostr_rsvps\"") || sql.contains("from \"meetup_event_rsvp_times\""))
        {
            seen.lock().unwrap().push(sql);
        }
    });

    loads
}

#[laravel::test]
async fn unlinked_rsvps_are_counted_in_sql_and_never_loaded(app: Application) -> laravel::Result<()> {
    let (_, event) = franken(true).await?;
    let linked = create!(User::factory() { name: "Linked Larissa" }).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, hours_ago(1), Some(&linked), None).await?;
    MeetupEventNostrRsvp::factory()
        .count(50)
        .recycle(&event)
        .create()
        .await?;
    MeetupEventNostrRsvp::factory()
        .tentative()
        .count(20)
        .recycle(&event)
        .create()
        .await?;
    let loads = rsvp_row_loads();

    let row = listed(&app, event.id).await;

    // The linked rows and the answer times that decide them, never the 70 unlinked ones.
    let loads = loads.lock().unwrap().clone();
    assert_eq!(loads.len(), 2, "{loads:?}");
    assert!(
        loads[0].contains("from \"meetup_event_nostr_rsvps\"") && loads[0].contains("is not null"),
        "{loads:?}"
    );
    assert!(loads[1].contains("from \"meetup_event_rsvp_times\""), "{loads:?}");
    assert_eq!(
        [
            &row["attendees"],
            &row["might_attendees"],
            &row["nostr_attendees"],
            &row["nostr_might_attendees"]
        ],
        [&json!(2), &json!(0), &json!(50), &json!(20)]
    );

    Ok(())
}

#[laravel::test]
async fn the_list_and_the_single_event_count_alike(app: Application) -> laravel::Result<()> {
    let (_, event) = franken(true).await?;
    let linked = create!(User::factory() { name: "Linked Larissa" }).await?;
    stored_rsvp(&event, NostrRsvpStatus::Tentative, hours_ago(1), Some(&linked), None).await?;
    MeetupEventNostrRsvp::factory()
        .count(7)
        .recycle(&event)
        .create()
        .await?;
    MeetupEventNostrRsvp::factory()
        .tentative()
        .count(3)
        .recycle(&event)
        .create()
        .await?;
    MeetupEventNostrRsvp::factory()
        .declined()
        .count(2)
        .recycle(&event)
        .create()
        .await?;

    let numbers = |row: &Value| {
        [
            row["attendees"].clone(),
            row["might_attendees"].clone(),
            row["nostr_attendees"].clone(),
            row["nostr_might_attendees"].clone(),
        ]
    };
    let from_list = listed(&app, event.id).await;
    let viewer = User::factory().create().await?;
    let from_rsvp = app
        .get(rsvp_api(&event))
        .token(token(&viewer).await?)
        .await
        .assert_ok()
        .json();

    let expected = [json!(1), json!(1), json!(7), json!(3)];
    assert_eq!(numbers(&from_list), expected);
    assert_eq!(numbers(&from_rsvp), expected);

    Ok(())
}

#[laravel::test]
async fn the_public_meetup_list_loads_only_linked_rows_and_no_answer_times_without_them(
    app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with("verein.einundzwanzig.space/*", 503);
    let (_, event) = franken(true).await?;
    MeetupEventNostrRsvp::factory()
        .count(30)
        .recycle(&event)
        .create()
        .await?;
    let loads = rsvp_row_loads();

    app.get("/api/meetups").await.assert_ok();

    let loads = loads.lock().unwrap().clone();
    assert_eq!(loads.len(), 1, "{loads:?}");
    assert!(
        loads[0].contains("from \"meetup_event_nostr_rsvps\"") && loads[0].contains("is not null"),
        "{loads:?}"
    );

    Ok(())
}

#[laravel::test]
async fn the_meetup_page_carries_the_nostr_counts_of_each_date(app: Application) -> laravel::Result<()> {
    let (meetup, event) = franken(true).await?;
    create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(5.days()).timestamp(),
        attendees: json!([]),
        might_attendees: json!([]),
    })
    .await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, hours_ago(1), None, None).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, hours_ago(1), None, None).await?;
    stored_rsvp(&event, NostrRsvpStatus::Tentative, hours_ago(1), None, None).await?;

    app.get("/de/meetup/franken")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("events.0.id", event.id)
        .equals("events.0.nostr_attendees", 2)
        .equals("events.0.nostr_might_attendees", 1)
        .equals("events.1.nostr_attendees", 0)
        .equals("events.1.nostr_might_attendees", 0);

    Ok(())
}

#[laravel::test]
async fn the_event_page_names_the_linked_user_and_counts_the_unlinked_ones(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("verein.einundzwanzig.space/*", 503);
    let (_, event) = franken(true).await?;
    let linked = create!(User::factory() { name: "Linked Larissa" }).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, hours_ago(1), Some(&linked), None).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, hours_ago(1), None, None).await?;

    app.get(format!("/de/meetup/franken/event/{}", event.id))
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("attendees", 2)
        .equals("attendees.1.name", "Linked Larissa")
        .equals("attendees.1.user.id", linked.id)
        .equals("nostrAttendees", 1)
        .equals("nostrMightAttendees", 0);

    Ok(())
}

#[laravel::test]
async fn withdrawing_on_the_event_page_is_stamped_and_beats_an_older_nostr_rsvp(
    app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with("verein.einundzwanzig.space/*", 503);
    let (_, event) = franken(true).await?;
    let user = create!(User::factory() { name: "Web Walter" }).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, hours_ago(1), Some(&user), None).await?;
    let page = format!("/de/meetup/franken/event/{}", event.id);

    app.get(&page)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("willShowUp", true);
    app.post(format!("{page}/rsvp"))
        .acting_as(&user)
        .from(&page)
        .form([("answer", "no")])
        .await
        .assert_redirect();
    app.get(&page)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("willShowUp", false)
        .has_count("attendees", 1);

    let event = MeetupEvent::find_or_fail(event.id).await?;
    assert_eq!(Attendance::of(&event).await?.attendees_count(), 1);
    let stamped = MeetupEventRsvpTime::query()
        .filter(MeetupEventRsvpTime::user_id.eq(user.id))
        .count()
        .await?;
    assert_eq!(stamped, 1);

    Ok(())
}

#[laravel::test]
async fn a_guest_sees_no_nostr_count_where_the_attendee_list_is_not_public(app: Application) -> laravel::Result<()> {
    let (_, event) = franken(false).await?;
    stored_rsvp(&event, NostrRsvpStatus::Accepted, hours_ago(1), None, None).await?;

    app.get(format!("/de/meetup/franken/event/{}", event.id))
        .await
        .assert_inertia()
        .equals("nostrAttendees", 0)
        .equals("nostrMightAttendees", 0);
    app.get("/de/meetup/franken")
        .await
        .assert_inertia()
        .equals("events.0.nostr_attendees", Value::Null)
        .equals("events.0.nostr_might_attendees", Value::Null);

    Ok(())
}
