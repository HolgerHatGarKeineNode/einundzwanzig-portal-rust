//! The PHP app's `NostrAddressApiTest`: the kind 31923 address on the public event payloads, which
//! clients name in the `a` tag of a kind 31925 RSVP. The key is on every row, null while the event
//! is unpublished, so a typed client sees one shape. The pubkey only makes coordinates valid.

use std::sync::{Arc, Mutex};

use app::models::{City, Country, Meetup, MeetupEvent, PersonalAccessToken, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

const PUBKEY: &str = "45df061ee03c855bdd2c3ecea528d5725e3331e465cd38f14bfe403422952a03";

fn coordinate(identifier: &str) -> String {
    format!("31923:{PUBKEY}:{identifier}")
}

async fn meetup(app: &Application) -> laravel::Result<Meetup> {
    meetup_with_rsvp(app, true).await
}

async fn meetup_with_rsvp(app: &Application, rsvp_enabled: bool) -> laravel::Result<Meetup> {
    app.travel_to("2026-10-18T12:00:00Z".parse::<Timestamp>()?);
    let country = create!(Country::factory() { code: "de" }).await?;
    let city = create!(City::factory() { country: &country }).await?;

    create!(Meetup::factory() { city: &city, visible_on_map: true, rsvp_enabled }).await
}

fn next_week() -> laravel::Result<Timestamp> {
    Ok("2026-10-25T19:00:00Z".parse()?)
}

async fn event(meetup: &Meetup, coordinate: Option<String>) -> laravel::Result<MeetupEvent> {
    let start = next_week()?;
    match coordinate {
        Some(nostr_coordinate) => create!(MeetupEvent::factory() { meetup, start, nostr_coordinate }).await,
        None => create!(MeetupEvent::factory() { meetup, start }).await,
    }
}

async fn row(app: &Application, path: &str, id: i64) -> Value {
    let body = app.get(path).await.assert_ok().json();
    body.as_array()
        .expect("a list")
        .iter()
        .find(|row| row["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("no row {id} at {path}"))
}

const BARE: &str = "/api/meetup-events";
const DATED: &str = "/api/meetup-events/2026-10-25";

#[laravel::test]
async fn both_list_paths_carry_the_address_of_a_published_event(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&app).await?;
    let event = event(&meetup, Some(coordinate("meetup-event-42"))).await?;

    for path in [BARE, DATED] {
        assert_eq!(
            row(&app, path, event.id).await["nostr_address"],
            coordinate("meetup-event-42")
        );
    }

    Ok(())
}

#[laravel::test]
async fn both_list_paths_keep_a_null_address_for_an_unpublished_event(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&app).await?;
    let event = event(&meetup, None).await?;

    for path in [BARE, DATED] {
        let row = row(&app, path, event.id).await;
        assert_eq!(row.get("nostr_address"), Some(&Value::Null), "{path}");
    }

    Ok(())
}

#[laravel::test]
async fn a_coordinate_that_is_no_kind_31923_address_is_not_handed_out(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&app).await?;
    let calendar = event(&meetup, Some(format!("31924:{PUBKEY}:meetup-1"))).await?;
    let malformed = event(&meetup, Some("31923:not-a-pubkey:meetup-event-1".to_owned())).await?;

    assert_eq!(row(&app, BARE, calendar.id).await["nostr_address"], Value::Null);
    assert_eq!(row(&app, BARE, malformed.id).await["nostr_address"], Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_mobile_list_carries_the_address_of_the_next_event(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&app).await?;
    event(&meetup, Some(coordinate("meetup-event-7"))).await?;

    let entry = row(&app, "/api/mobile/meetups", meetup.id).await;
    assert_eq!(entry["next_event_nostr_address"], coordinate("meetup-event-7"));
    assert_eq!(entry["next_event_start"], "2026-10-25 19:00");
    let keys: Vec<&str> = entry
        .as_object()
        .expect("an entry")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys[keys.len() - 3..],
        ["next_event_start", "next_event_start_iso", "next_event_nostr_address"]
    );

    Ok(())
}

/// The address belongs to the same event as `next_event_start`: a published past event and a
/// published later one exist, and the unpublished next one decides that there is none.
#[laravel::test]
async fn the_mobile_address_is_the_next_events_and_no_other(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&app).await?;
    create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: "2026-10-17T12:00:00Z".parse::<Timestamp>()?,
        nostr_coordinate: coordinate("meetup-event-past"),
    })
    .await?;
    let next = "2026-10-21T19:00:00Z".parse::<Timestamp>()?;
    create!(MeetupEvent::factory() { meetup: &meetup, start: next }).await?;
    create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: "2026-10-28T12:00:00Z".parse::<Timestamp>()?,
        nostr_coordinate: coordinate("meetup-event-later"),
    })
    .await?;

    let entry = row(&app, "/api/mobile/meetups", meetup.id).await;
    assert_eq!(entry["next_event_start"], "2026-10-21 19:00");
    assert_eq!(entry.get("next_event_nostr_address"), Some(&Value::Null));

    Ok(())
}

#[laravel::test]
async fn a_meetup_without_a_next_event_has_a_null_mobile_address(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&app).await?;

    let entry = row(&app, "/api/mobile/meetups", meetup.id).await;
    assert_eq!(entry["next_event_start"], Value::Null);
    assert_eq!(entry.get("next_event_nostr_address"), Some(&Value::Null));

    Ok(())
}

async fn token(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

/// The usage probe: shipped app builds keep calling the REST RSVP endpoint, and this line measures
/// when that ends. The user agent names the build.
#[laravel::test]
async fn a_rest_rsvp_is_logged_with_the_event_the_user_and_the_user_agent(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&app).await?;
    let event = event(&meetup, None).await?;
    let user = create!(User::factory() { name: "Satoshi" }).await?;
    let bearer = token(&user).await?;

    let lines = captured(async {
        app.post(format!("/api/meetup-events/{}/rsvp", event.id))
            .token(bearer)
            .header("user-agent", "EinundzwanzigApp/1.4.2 (Android)")
            .json(json!({ "status": "attending" }))
            .await
            .assert_ok()
            .assert_json(json!({ "status": "attending", "attendees": 1 }));
    })
    .await;

    let mut expected = vec![
        ("message".to_owned(), "REST RSVP received".to_owned()),
        ("meetup_event_id".to_owned(), event.id.to_string()),
        ("user_agent".to_owned(), "EinundzwanzigApp/1.4.2 (Android)".to_owned()),
        ("user_id".to_owned(), user.id.to_string()),
    ];
    expected.sort();
    assert_eq!(rsvp_lines(&lines), [expected]);

    Ok(())
}

#[laravel::test]
async fn a_rest_rsvp_refused_because_rsvp_is_off_is_logged_too(app: Application) -> laravel::Result<()> {
    let meetup = meetup_with_rsvp(&app, false).await?;
    let event = event(&meetup, None).await?;
    let user = User::factory().create().await?;
    let bearer = token(&user).await?;

    let lines = captured(async {
        app.post(format!("/api/meetup-events/{}/rsvp", event.id))
            .token(bearer)
            .json(json!({ "status": "attending" }))
            .await
            .assert_unprocessable();
    })
    .await;

    let lines = rsvp_lines(&lines);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains(&("meetup_event_id".to_owned(), event.id.to_string())));
    assert!(lines[0].contains(&("user_id".to_owned(), user.id.to_string())));

    Ok(())
}

type Line = Vec<(String, String)>;

/// The RSVP lines among the captured ones, each with its fields sorted by name.
fn rsvp_lines(lines: &[Line]) -> Vec<Line> {
    let message = ("message".to_owned(), "REST RSVP received".to_owned());
    lines
        .iter()
        .filter(|line| line.contains(&message))
        .map(|line| {
            let mut line = line.clone();
            line.sort();
            line
        })
        .collect()
}

/// The `info` events the future logs on this thread, each as its fields in order. The test
/// runtime runs on one thread, so the request is served inside the scoped dispatcher.
async fn captured(future: impl Future<Output = ()>) -> Vec<Line> {
    let capture = Capture::default();
    let lines = Arc::clone(&capture.lines);
    let _guard = tracing::dispatcher::set_default(&tracing::Dispatch::new(capture));
    future.await;
    lines.lock().expect("the capture lock").clone()
}

#[derive(Default)]
struct Capture {
    lines: Arc<Mutex<Vec<Line>>>,
}

struct Fields(Line);

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.push((field.name().to_owned(), value.to_owned()));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.0.push((field.name().to_owned(), format!("{value:?}")));
    }
}

impl Subscriber for Capture {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        *metadata.level() == tracing::Level::INFO
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut fields = Fields(Vec::new());
        event.record(&mut fields);
        self.lines.lock().expect("the capture lock").push(fields.0);
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}
