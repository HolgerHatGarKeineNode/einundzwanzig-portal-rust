//! `nostr:publish`'s note language and its failure report, modelled on the PHP tests
//! NostrPublishUntranslatedLocaleTest and NostrPublishFailureIsLoggedTest. The note relay runs on
//! 127.0.0.1.

mod fake_relay;
mod log_capture;

use std::sync::LazyLock;

use app::models::{City, Country, Meetup, MeetupEvent};
use fake_relay::{Answer, FakeRelay, signed_with_tags, test_key};
use k256::schnorr::SigningKey;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use log_capture::Logs;

struct Rig {
    key: SigningKey,
    relay: FakeRelay,
}

impl Rig {
    fn new(answer: Answer) -> Self {
        Self {
            key: test_key(),
            relay: FakeRelay::answering(answer),
        }
    }

    fn app(&self, env: &[(&str, &str)]) -> Application {
        app::testing::configure()
            .with_env("APP_URL", "http://portal.test")
            .with_env("NOSTR_NOTE_NSEC", hex::encode(self.key.to_bytes()))
            .with_env("NOSTR_NOTE_RELAYS", self.relay.url.clone())
            .with_envs(env.iter().copied())
            .create()
    }

    fn notes(&self) -> Vec<String> {
        self.relay
            .published()
            .iter()
            .map(|event| event["content"].as_str().unwrap().to_owned())
            .collect()
    }
}

static LOCALES: LazyLock<Rig> = LazyLock::new(|| Rig::new(Answer::Accept));
static REFUSED: LazyLock<Rig> = LazyLock::new(|| Rig::new(Answer::Refuse));
static TITLED: LazyLock<Rig> = LazyLock::new(|| Rig::new(Answer::Accept));
static UNTRANSLATED: LazyLock<Rig> = LazyLock::new(|| Rig::new(Answer::Accept));

/// The note key's NIP-65 relay list on a directory relay: the outbox is `outbox`, an older list
/// named `stale`, and `Rig::relay` is only the configured stand-in.
struct Outbox {
    rig: Rig,
    outbox: FakeRelay,
    stale: FakeRelay,
    directory: FakeRelay,
}

static OUTBOX: LazyLock<Outbox> = LazyLock::new(|| {
    let rig = Rig::new(Answer::Accept);
    let outbox = FakeRelay::answering(Answer::Accept);
    let stale = FakeRelay::answering(Answer::Accept);
    let list = |created_at, url: &str, marker: &str| {
        let tag = ["r", url, marker]
            .into_iter()
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect();
        signed_with_tags(&rig.key, 10002, created_at, &[tag], "")
    };
    let directory = FakeRelay::matching(vec![
        list(1_700_000_000, &stale.url, ""),
        list(1_800_000_000, &outbox.url, "write"),
    ]);

    Outbox {
        rig,
        outbox,
        stale,
        directory,
    }
});

fn outbox_app() -> Application {
    OUTBOX.rig.app(&[("NOSTR_RELAYS", OUTBOX.directory.url.as_str())])
}

fn locales_app() -> Application {
    LOCALES.app(&[])
}

fn refused_app() -> Application {
    REFUSED.app(&[])
}

fn titled_app() -> Application {
    TITLED.app(&[])
}

/// A fallback language without a translation file, so a country without its own one has no text.
fn untranslated_app() -> Application {
    UNTRANSLATED.app(&[("APP_FALLBACK_LOCALE", "xx")])
}

async fn meetup_in(code: &str) -> laravel::Result<Meetup> {
    let country = create!(Country::factory() { code }).await?;
    let city = create!(City::factory() { country: &country }).await?;

    create!(Meetup::factory() { city: &city }).await
}

/// Countries without a language file of their own used to publish the bare translation key.
#[laravel::test(app = locales_app)]
async fn a_country_without_its_own_language_file_gets_a_translated_note(app: Application) -> laravel::Result<()> {
    for (code, opening) in [
        ("FR", "has scheduled a new event:"),
        ("us", "has scheduled a new event:"),
        ("CZ", "vypisuje nový termín:"),
        ("AT", "hat einen neuen Termin eingestellt:"),
    ] {
        let meetup = meetup_in(code).await?;
        create!(MeetupEvent::factory() { meetup: &meetup, start: laravel::now().plus(1.day()) }).await?;

        app.command("nostr:publish --model=MeetupEvent")
            .await
            .assert_successful();

        let note = LOCALES.notes().pop().unwrap();
        assert!(!note.contains("nostr."), "{code}: {note}");
        assert!(note.starts_with(&meetup.name), "{code}: {note}");
        assert!(note.contains(opening), "{code}: {note}");
    }

    Ok(())
}

/// The scheduler keeps only the exit code; the reason has to reach the log.
#[laravel::test(app = refused_app)]
async fn a_failed_publish_logs_its_reason(app: Application) -> laravel::Result<()> {
    let (logs, _guard) = Logs::capture();
    let meetup = meetup_in("de").await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup, start: laravel::now().plus(1.day()) }).await?;

    let result = app.command("nostr:publish --model=MeetupEvent").await;

    assert_eq!(result.exit_code(), 1, "{result:?}");
    let message = "Failed to publish for MeetupEvent: no relay accepted the note.";
    result.assert_error_output_contains(message);
    let warnings = logs.warned(message);
    assert_eq!(warnings.len(), 1, "{:?}", logs.warnings());
    assert_eq!(warnings[0].field("command"), Some("nostr:publish"));
    assert_eq!(warnings[0].field("model"), Some("App\\Models\\MeetupEvent"));
    assert_eq!(warnings[0].field("id"), Some(event.id.to_string().as_str()));

    Ok(())
}

/// The event's own title leads the date line; an untitled event's note is unchanged.
#[laravel::test(app = titled_app)]
async fn a_titled_event_names_its_title_before_the_date(app: Application) -> laravel::Result<()> {
    app.travel_to("2027-03-01T12:00:00Z".parse::<Timestamp>()?);
    let meetup = meetup_in("de").await?;
    let start = "2027-03-04T18:30:00Z".parse::<Timestamp>()?;
    create!(MeetupEvent::factory() { meetup: &meetup, start, title: "Bitcoin-Stammtisch" }).await?;
    app.command("nostr:publish --model=MeetupEvent")
        .await
        .assert_successful();
    create!(MeetupEvent::factory() { meetup: &meetup, start }).await?;
    app.command("nostr:publish --model=MeetupEvent")
        .await
        .assert_successful();

    let notes = TITLED.notes();
    assert!(
        notes[0].contains("eingestellt:\nBitcoin-Stammtisch — 2027-03-04 19:30 (CET)\n"),
        "{}",
        notes[0]
    );
    assert!(
        notes[1].contains("eingestellt:\n2027-03-04 19:30 (CET)\n"),
        "{}",
        notes[1]
    );

    Ok(())
}

/// Without a translation the PHP `getText` returns no text, and so nothing is published.
#[laravel::test(app = untranslated_app)]
async fn a_locale_without_a_translation_gets_no_text_and_publishes_nothing(app: Application) -> laravel::Result<()> {
    let untranslated = create!(MeetupEvent::factory() {
        meetup: &meetup_in("FR").await?,
        start: laravel::now().plus(1.day()),
    })
    .await?;

    let result = app.command("nostr:publish --model=MeetupEvent").await;

    assert_eq!(result.exit_code(), 1, "{result:?}");
    result.assert_error_output_contains("No text generated for MeetupEvent");
    assert!(UNTRANSLATED.notes().is_empty());
    assert_eq!(MeetupEvent::find(untranslated.id).await?.unwrap().nostr_status, None);

    // A country with its own translation file publishes as before.
    create!(MeetupEvent::factory() { meetup: &meetup_in("de").await?, start: laravel::now().plus(1.day()) }).await?;
    app.command("nostr:publish --model=MeetupEvent")
        .await
        .assert_successful();
    let notes = UNTRANSLATED.notes();
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("hat einen neuen Termin eingestellt:"), "{}", notes[0]);

    Ok(())
}

/// NIP-65: a key's events go to the relays its newest relay list names for writing; the configured
/// note relays only stand in while no list is found.
#[laravel::test(app = outbox_app)]
async fn a_note_goes_to_the_outbox_of_its_key(app: Application) -> laravel::Result<()> {
    let meetup = meetup_in("de").await?;
    create!(MeetupEvent::factory() { meetup: &meetup, start: laravel::now().plus(1.day()) }).await?;

    app.command("nostr:publish --model=MeetupEvent")
        .await
        .assert_successful();

    assert_eq!(OUTBOX.outbox.published().len(), 1);
    assert!(OUTBOX.stale.published().is_empty());
    assert!(OUTBOX.rig.relay.published().is_empty());
    assert!(OUTBOX.directory.published().is_empty());
    assert_eq!(OUTBOX.directory.relay_list_lookups().len(), 1);

    Ok(())
}
