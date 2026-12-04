//! The NIP-52 calendar and the kind 1 notes against what the PHP app did with the same rows.
//!
//! tools/nostr-oracle ran every step of tests/fixtures/nostr_publish_scenario.json through the
//! PHP commands, one process per step as the scheduler runs them, with its relay transmitter and
//! `noscl` replaced by recorders, and wrote the signed events, the output and the rows after each
//! step to nostr_publish_vectors.json. Each test here replays a scenario with a key generated in
//! the test and relays on 127.0.0.1, and compares everything except the key, the event id and the
//! signature: kind, `created_at`, tags and content byte for byte, each output line, the exit code,
//! and the rows, with every stored fingerprint traced back to the event it was taken from.
//!
//! The oracle ran before the PHP app's 7de64b0 (issue #157); since then `NostrTrait::getText` leads
//! a titled event's date line with its title. The one note that concerns, event 9101's, is amended
//! by hand to that text instead of re-running the oracle.

mod fake_relay;

use std::collections::HashMap;
use std::sync::LazyLock;

use app::nostr::Payload;
use fake_relay::{Answer, Event, FakeRelay, event_id, npub, pubkey, test_key};
use k256::schnorr::{Signature, SigningKey, VerifyingKey};
use laravel::db;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

static SCENARIO: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("fixtures/nostr_publish_scenario.json")).unwrap());

static VECTORS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("fixtures/nostr_publish_vectors.json")).unwrap());

const OLD_RELAYS: [&str; 2] = ["ws://relay-a.oracle.invalid", "ws://relay-b.oracle.invalid"];

/// Insertion order; the fixture's JSON object doesn't keep one.
const TABLES: [&str; 8] = [
    "countries",
    "regions",
    "cities",
    "meetups",
    "meetup_events",
    "lecturers",
    "courses",
    "course_events",
];

/// The PHP observers recorded these; the Rust change feed has no course resource yet.
const UNRECORDED_RESOURCES: [&str; 2] = ["course", "course-event"];

type Redactions = Vec<(String, &'static str)>;

/// The signing keys and relays of one test.
struct Rig {
    key: SigningKey,
    relays: [FakeRelay; 2],
    note_key: SigningKey,
    note_relay: FakeRelay,
}

impl Rig {
    fn new() -> Self {
        Self {
            key: test_key(),
            relays: [
                FakeRelay::answering(Answer::Accept),
                FakeRelay::answering(Answer::Accept),
            ],
            note_key: test_key(),
            note_relay: FakeRelay::answering(Answer::Accept),
        }
    }

    fn app(&self, publisher_key: &str) -> Application {
        harness()
            .with_env("NOSTR_PUBLISHER_NSEC", publisher_key)
            .with_env("NOSTR_RELAYS", format!("{},{}", self.relays[0].url, self.relays[1].url))
            .with_env("NOSTR_NOTE_NSEC", hex::encode(self.note_key.to_bytes()))
            .with_env("NOSTR_NOTE_RELAYS", self.note_relay.url.clone())
            .create()
    }

    fn keyed_app(&self) -> Application {
        self.app(&hex::encode(self.key.to_bytes()))
    }

    /// The same answers from every relay, so "a relay accepted it" is the scripted answer.
    fn answer(&self, accepted: &[bool]) {
        for relay in self.relays.iter().chain([&self.note_relay]) {
            relay.answer_next(accepted);
        }
    }

    fn redactions(&self) -> Redactions {
        vec![
            (pubkey(&self.key), "{pubkey}"),
            (npub(&self.key), "{npub}"),
            (self.relays[0].url.clone(), "{relay0}"),
            (self.relays[1].url.clone(), "{relay1}"),
        ]
    }
}

fn harness() -> ApplicationBuilder {
    app::testing::configure().with_envs([("APP_URL", "http://portal.test"), ("CHANGE_LOG_ENABLED", "true")])
}

fn old_redactions() -> Redactions {
    vec![
        (VECTORS["pubkey"].as_str().unwrap().to_owned(), "{pubkey}"),
        (VECTORS["npub"].as_str().unwrap().to_owned(), "{npub}"),
        (OLD_RELAYS[0].to_owned(), "{relay0}"),
        (OLD_RELAYS[1].to_owned(), "{relay1}"),
    ]
}

static CALENDAR: LazyLock<Rig> = LazyLock::new(Rig::new);
static REFUSED: LazyLock<Rig> = LazyLock::new(Rig::new);
static NOTES: LazyLock<Rig> = LazyLock::new(Rig::new);
static KEYS: LazyLock<Rig> = LazyLock::new(Rig::new);
static TITLES: LazyLock<Rig> = LazyLock::new(Rig::new);

fn calendar_app() -> Application {
    CALENDAR.keyed_app()
}

fn refused_app() -> Application {
    REFUSED.keyed_app()
}

fn notes_app() -> Application {
    NOTES.keyed_app()
}

fn keyless_app() -> Application {
    KEYS.app("")
}

fn zero_key_app() -> Application {
    KEYS.app("0")
}

fn short_nsec_app() -> Application {
    KEYS.app("nsec1qqqqqqqq")
}

fn non_hex_app() -> Application {
    KEYS.app("zz")
}

fn whoami_app() -> Application {
    KEYS.keyed_app()
}

fn titles_app() -> Application {
    TITLES.keyed_app()
}

#[test]
fn the_php_events_carry_the_ids_and_signatures_they_claim() {
    let mut checked = 0;
    for steps in VECTORS["scenarios"].as_object().unwrap().values() {
        for transmitted in steps
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|step| step["transmitted"].as_array().unwrap())
        {
            let event: Event = serde_json::from_value(transmitted["event"].clone()).unwrap();
            let canonical = hex::encode(event_id(
                &event.pubkey,
                event.created_at,
                event.kind,
                &event.tags,
                &event.content,
            ));

            if event.content.contains(['\u{2028}', '\u{2029}']) {
                // swentel escaped both separators before hashing, which NIP-01 doesn't; the Rust
                // app signs the canonical id instead.
                assert_ne!(canonical, event.id);
                assert_eq!(swentel_id(&event), event.id);
            } else {
                assert_eq!(canonical, event.id);
                assert!(event.verify(), "event {} does not verify", event.id);
            }
            assert!(signature_holds(&event), "signature of {}", event.id);
            checked += 1;
        }
    }

    assert_eq!(checked, 18);
}

#[laravel::test(app = calendar_app)]
async fn the_calendar_goes_out_as_the_php_app_sent_it(app: Application) -> laravel::Result<()> {
    replay(&app, &CALENDAR, "calendar", None).await
}

#[laravel::test(app = refused_app)]
async fn a_refused_event_leaves_the_rows_as_the_php_app_did(app: Application) -> laravel::Result<()> {
    replay(&app, &REFUSED, "calendar_refused", None).await
}

#[laravel::test(app = notes_app)]
async fn the_notes_say_what_the_php_app_had_noscl_say(app: Application) -> laravel::Result<()> {
    replay(&app, &NOTES, "notes", None).await?;

    let notes: Vec<Event> = NOTES
        .note_relay
        .published()
        .into_iter()
        .map(|event| serde_json::from_value(event).unwrap())
        .collect();
    assert_eq!(notes.len(), 9);
    for note in &notes {
        assert!(note.verify());
        assert_eq!(note.pubkey, pubkey(&NOTES.note_key));
        assert_eq!((note.kind, note.tags.len(), note.created_at), (1, 0, 1_796_904_000));
    }
    let status = db::query!("SELECT nostr_status FROM meetup_events WHERE id = 9101")
        .scalar::<String>()
        .await?
        .unwrap();
    let (id, relay) = (&notes[2].id, &NOTES.note_relay.url);
    assert_eq!(
        status,
        format!("Sent event {id} to '{relay}'.\nSeen {id} on '{relay}'.")
    );

    Ok(())
}

/// `NostrTrait::getText` since issue #157: an event's own title leads the date line.
#[laravel::test(app = titles_app)]
async fn the_event_title_leads_the_date_line_of_the_note(app: Application) -> laravel::Result<()> {
    use app::models::{City, Country, Meetup, MeetupEvent};
    use laravel::model::create;

    app.travel_to("2026-12-01T12:00:00Z".parse::<Timestamp>()?);
    let country = create!(Country::factory() { code: "de" }).await?;
    let city = create!(City::factory() { country: &country }).await?;
    let meetup = create!(Meetup::factory() { city: &city, name: "Bitcoin Meetup Erfurt" }).await?;
    let start = "2026-12-03T18:30:00Z".parse::<Timestamp>()?;
    create!(MeetupEvent::factory() { meetup: &meetup, start: start, title: None::<String> }).await?;
    let note = |index: usize| {
        TITLES.note_relay.published()[index]["content"]
            .as_str()
            .unwrap()
            .to_owned()
    };

    TITLES.answer(&[true]);
    app.command_args(["nostr:publish", "--model=MeetupEvent"])
        .await
        .assert_successful();
    assert!(note(0).contains("\n2026-12-03 19:30 (CET)\n"), "{}", note(0));

    create!(MeetupEvent::factory() { meetup: &meetup, start: start, title: Some("Einsteigerabend") }).await?;
    TITLES.answer(&[true]);
    app.command_args(["nostr:publish", "--model=MeetupEvent"])
        .await
        .assert_successful();
    assert!(
        note(1).contains("\nEinsteigerabend — 2026-12-03 19:30 (CET)\n"),
        "{}",
        note(1)
    );

    Ok(())
}

#[laravel::test(app = keyless_app)]
async fn without_a_key_nothing_is_signed(app: Application) -> laravel::Result<()> {
    replay(&app, &KEYS, "keys", Some(&[0, 2, 3])).await
}

#[laravel::test(app = zero_key_app)]
async fn a_key_of_zero_counts_as_unset_where_php_tested_it_for_truth(app: Application) -> laravel::Result<()> {
    replay(&app, &KEYS, "keys", Some(&[1])).await
}

#[laravel::test(app = short_nsec_app)]
async fn an_nsec_that_does_not_decode_is_reported(app: Application) -> laravel::Result<()> {
    replay(&app, &KEYS, "keys", Some(&[4])).await
}

#[laravel::test(app = non_hex_app)]
async fn a_hex_key_that_does_not_decode_is_reported(app: Application) -> laravel::Result<()> {
    replay(&app, &KEYS, "keys", Some(&[5])).await
}

/// The framework draws the table, not Symfony, so the cells are compared instead of the frame.
#[laravel::test(app = whoami_app)]
async fn whoami_shows_the_identity_as_a_table(app: Application) -> laravel::Result<()> {
    seed(&pubkey(&KEYS.key)).await?;
    let old = old_step("keys", 6);

    let result = app.command("nostr:whoami").await;

    assert_eq!(u64::from(result.exit_code()), old["exit"].as_u64().unwrap());
    let (old_out, old_err) = old_lines(old);
    assert_eq!(
        cells(&redact(result.output(), &KEYS.redactions())),
        cells(&old_out.join("\n"))
    );
    assert_eq!(lines(result.error_output(), &KEYS.redactions()), old_err);

    Ok(())
}

/// Run the scenario's steps, or the chosen ones, and compare each with the PHP run.
async fn replay(app: &Application, rig: &Rig, scenario: &str, only: Option<&[usize]>) -> laravel::Result<()> {
    seed(&pubkey(&rig.key)).await?;
    let now = SCENARIO["now"].as_str().unwrap().replace(' ', "T");
    app.travel_to(format!("{now}Z").parse::<Timestamp>()?);

    let mut old_fingerprints = Fingerprints::default();
    let mut new_fingerprints = Fingerprints::default();
    let (mut events_seen, mut notes_seen) = (0, 0);
    for (index, step) in SCENARIO["scenarios"][scenario].as_array().unwrap().iter().enumerate() {
        if only.is_some_and(|only| !only.contains(&index)) {
            continue;
        }
        let old = old_step(scenario, index);
        let context = format!("{scenario} step {index}: {}", step["args"]);
        let accepted: Vec<bool> = step["accept"]
            .as_array()
            .map(|answers| answers.iter().map(|answer| answer.as_bool().unwrap()).collect())
            .unwrap_or_default();
        rig.answer(&accepted);

        let args = step["args"].as_array().unwrap().iter().map(|arg| arg.as_str().unwrap());
        let result = app.command_args(args).await;

        assert_eq!(
            u64::from(result.exit_code()),
            old["exit"].as_u64().unwrap(),
            "{context}\n{result:?}"
        );
        let (old_out, old_err) = old_lines(old);
        assert_eq!(lines(result.output(), &rig.redactions()), old_out, "{context}: stdout");
        assert_eq!(
            lines(result.error_output(), &rig.redactions()),
            old_err,
            "{context}: stderr"
        );

        let sent = rig.relays[0].published();
        let old_sent = old["transmitted"].as_array().unwrap();
        assert_eq!(sent.len() - events_seen, old_sent.len(), "{context}: events sent");
        for (new, old) in sent[events_seen..].iter().zip(old_sent) {
            let new: Event = serde_json::from_value(new.clone()).unwrap();
            let old: Event = serde_json::from_value(old["event"].clone()).unwrap();
            assert!(new.verify(), "{context}: {new:?}");
            assert_eq!(new.pubkey, pubkey(&rig.key));
            assert_eq!(new.created_at, old.created_at, "{context}: created_at");
            assert_eq!(
                new_fingerprints.add(&new, &rig.redactions()),
                old_fingerprints.add(&old, &old_redactions()),
                "{context}: kind, tags and content"
            );
        }
        events_seen = sent.len();

        let notes: Vec<String> = rig.note_relay.published()[notes_seen..]
            .iter()
            .map(|event| event["content"].as_str().unwrap().to_owned())
            .collect();
        notes_seen += notes.len();
        let old_notes: Vec<&str> = old["noscl"]
            .as_array()
            .unwrap()
            .iter()
            .map(|command| command[2].as_str().unwrap())
            .collect();
        assert_eq!(notes, old_notes, "{context}: notes");

        let mut old_state = old["state"].clone();
        let unrecorded = take_unrecorded(&mut old_state);
        assert!(
            unrecorded
                .iter()
                .all(|change| UNRECORDED_RESOURCES.contains(&change["resource"].as_str().unwrap())),
            "{context}"
        );
        assert_eq!(
            comparable(state().await?, &new_fingerprints, &rig.redactions()),
            comparable(old_state, &old_fingerprints, &old_redactions()),
            "{context}: rows"
        );
    }

    Ok(())
}

fn old_step(scenario: &str, index: usize) -> &'static Value {
    &VECTORS["scenarios"][scenario][index]
}

/// The PHP output as the Rust console splits it: plain lines on stdout, styled ones on stderr.
fn old_lines(old: &Value) -> (Vec<String>, Vec<String>) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    for line in old["lines"].as_array().unwrap() {
        let text = redact(line["text"].as_str().unwrap(), &old_redactions());
        match line["style"].as_str().unwrap() {
            "plain" => out.push(text),
            _ => err.push(text),
        }
    }
    // An empty output reads back as one empty line.
    if out == [""] {
        out.clear();
    }

    (out, err)
}

fn lines(output: &str, redactions: &Redactions) -> Vec<String> {
    let output = output.strip_suffix('\n').unwrap_or(output);
    if output.is_empty() {
        return Vec::new();
    }

    output.split('\n').map(|line| redact(line, redactions)).collect()
}

/// The field and value of each row of a two-column table, in any frame; a value spread over
/// several rows is joined with newlines.
fn cells(table: &str) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = Vec::new();
    for line in table.lines().filter(|line| line.starts_with(['|', '│'])) {
        let cells: Vec<&str> = line
            .split(['|', '│', '┆'])
            .map(str::trim)
            .filter(|cell| !cell.is_empty())
            .collect();
        match (cells.as_slice(), rows.last_mut()) {
            ([value], Some((_, previous))) => {
                previous.push('\n');
                previous.push_str(value);
            }
            ([field, value], _) => rows.push(((*field).to_owned(), (*value).to_owned())),
            _ => panic!("unexpected table row: {line}"),
        }
    }

    rows
}

fn redact(text: &str, redactions: &Redactions) -> String {
    redactions.iter().fold(text.to_owned(), |text, (value, placeholder)| {
        text.replace(value.as_str(), placeholder)
    })
}

/// The payload of every event a run sent, by fingerprint, so that a stored `nostr_payload_hash`
/// reads as the payload it was taken from.
#[derive(Default)]
struct Fingerprints(HashMap<String, String>);

impl Fingerprints {
    /// Remember the event's payload and return it with the key redacted.
    fn add(&mut self, event: &Event, redactions: &Redactions) -> String {
        let payload = Payload {
            kind: event.kind,
            tags: event.tags.clone(),
            content: event.content.clone(),
        };
        let redacted = redact(&payload.to_json(), redactions);
        self.0.insert(payload.fingerprint(), redacted.clone());

        redacted
    }
}

/// The rows with the key redacted, each fingerprint replaced by the payload it was taken from,
/// and a note's status reduced to its presence: noscl's report named noscl's relays.
fn comparable(mut state: Value, fingerprints: &Fingerprints, redactions: &Redactions) -> Value {
    for table in ["meetups", "meetup_events", "courses", "course_events"] {
        for row in state[table].as_array_mut().unwrap() {
            if let Some(hash) = row.get("nostr_payload_hash").and_then(Value::as_str) {
                let traced = fingerprints
                    .0
                    .get(hash)
                    .cloned()
                    .unwrap_or_else(|| format!("untraced {hash}"));
                row["nostr_payload_hash"] = json!(traced);
            }
            if row["nostr_status"].is_string() {
                row["nostr_status"] = json!("(reported)");
            }
        }
    }

    serde_json::from_str(&redact(&state.to_string(), redactions)).unwrap()
}

fn take_unrecorded(state: &mut Value) -> Vec<Value> {
    let changes = state["api_changes"].as_array_mut().unwrap();
    let (unrecorded, recorded) = changes
        .drain(..)
        .partition(|change| UNRECORDED_RESOURCES.contains(&change["resource"].as_str().unwrap()));
    *changes = recorded;

    unrecorded
}

/// The fixture rows as the oracle inserted them: only the columns each row names.
async fn seed(pubkey: &str) -> laravel::Result<()> {
    db::query!(
        "TRUNCATE countries, regions, cities, meetups, meetup_events, lecturers, courses, course_events,
            api_changes RESTART IDENTITY CASCADE"
    )
    .unprepared()
    .await?;
    db::query!(
        "CREATE FUNCTION pg_temp.seed_row(target text, data json) RETURNS void LANGUAGE plpgsql AS $$
            DECLARE columns text;
            BEGIN
                SELECT string_agg(quote_ident(name), ', ') INTO columns FROM json_object_keys(data) AS name;
                EXECUTE format('INSERT INTO %I (%s) SELECT %s FROM json_populate_record(null::%I, $1)',
                    target, columns, columns, target) USING data;
            END $$"
    )
    .unprepared()
    .await?;

    for table in TABLES {
        for row in SCENARIO["rows"][table].as_array().unwrap() {
            let row = row.to_string().replace("{pubkey}", pubkey);
            db::query!("SELECT pg_temp.seed_row({table}, {row}::json)")
                .statement()
                .await?;
        }
    }

    Ok(())
}

/// The columns the oracle printed after each step.
async fn state() -> laravel::Result<Value> {
    let json = db::query!(
        "SELECT json_build_object(
            'meetups', (SELECT coalesce(json_agg(t ORDER BY t.id), '[]') FROM (SELECT id, nostr_coordinate,
                nostr_payload_hash, nostr_status, is_active, updated_at::text AS updated_at FROM meetups) t),
            'meetup_events', (SELECT coalesce(json_agg(t ORDER BY t.id), '[]') FROM (SELECT id, nostr_coordinate,
                nostr_payload_hash, nostr_status, updated_at::text AS updated_at FROM meetup_events) t),
            'courses', (SELECT coalesce(json_agg(t ORDER BY t.id), '[]') FROM (SELECT id, nostr_status,
                updated_at::text AS updated_at FROM courses) t),
            'course_events', (SELECT coalesce(json_agg(t ORDER BY t.id), '[]') FROM (SELECT id, nostr_status,
                updated_at::text AS updated_at FROM course_events) t),
            'api_changes', (SELECT coalesce(json_agg(t ORDER BY t.id), '[]') FROM (SELECT id, resource,
                resource_id, action FROM api_changes) t)
        )::text"
    )
    .scalar::<String>()
    .await?
    .unwrap();

    let mut state: Value = serde_json::from_str(&json)?;
    for change in state["api_changes"].as_array_mut().unwrap() {
        change.as_object_mut().unwrap().remove("id");
    }

    Ok(state)
}

/// swentel's `Sign::serializeEvent`: `json_encode` with unescaped slashes and unicode, which still
/// escapes U+2028 and U+2029.
fn swentel_id(event: &Event) -> String {
    let serialized = app::php::json::encode(&(
        0,
        &event.pubkey,
        event.created_at,
        event.kind,
        &event.tags,
        &event.content,
    ));

    hex::encode(Sha256::digest(serialized))
}

fn signature_holds(event: &Event) -> bool {
    let key = VerifyingKey::from_slice(&hex::decode(&event.pubkey).unwrap()).unwrap();
    let signature = Signature::try_from(hex::decode(&event.sig).unwrap().as_slice()).unwrap();

    key.verify_raw(&hex::decode(&event.id).unwrap(), &signature).is_ok()
}
