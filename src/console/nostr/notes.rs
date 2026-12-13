//! `nostr:publish`: the kind 1 note announcing a new meetup, meetup event, course or course date,
//! in the language and on the portal domain of its country.
//!
//! The PHP app handed the text to the `noscl` binary, which signed it with a key from its own
//! config file, reported every failure with exit code 0 and was archived upstream in 2024. Here
//! the note is signed in-process with `NOSTR_NOTE_NSEC` and sent to `NOSTR_NOTE_RELAYS`; it counts
//! as published only when a relay accepted it, and `nostr_status` keeps noscl's report lines.

use std::time::Duration;

use laravel::console::{Console, command};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;

use super::{FAILURE, INVALID, SUCCESS, normalised_meetup_text, normalised_prose, unix_seconds};
use crate::changes::{self, Action};
use crate::config::services::NostrConfig;
use crate::localization::{self, Translator};
use crate::models::{City, Course, CourseEvent, Meetup, MeetupEvent};
use crate::nostr::event::{parse_keys, sign};
use crate::nostr::{Payload, outbox, relay};
use crate::php;

/// Per relay; all relays are asked at once.
const RELAY_TIMEOUT: Duration = Duration::from_secs(10);

const KIND_TEXT_NOTE: u32 = 1;

const DEFAULT_COUNTRY: &str = "de";

/// Publish the newest unannounced item of `--model` (Meetup, MeetupEvent, Course or CourseEvent) as a Nostr note.
#[command("nostr:publish")]
async fn publish(
    /// Meetup, MeetupEvent, Course or CourseEvent.
    #[arg(long)]
    model: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let model = model.unwrap_or_default();
    let Some(item) = next(&model).await? else {
        return Ok(match Item::supports(&model) {
            true => {
                console.info(format!("No unpublished items for model: {model}"));
                SUCCESS
            }
            false => {
                console.error(format!("Unsupported model: {model}"));
                INVALID
            }
        });
    };

    let country = item.country_code();
    let translator = laravel::resolve::<Translator>().await?;
    let locale = note_locale(&country, translator.fallback_locale());
    localization::set_locale(&locale);
    if !translator.has(&locale, item.text_key()) {
        return Ok(fail_run(console, &format!("No text generated for {model}"), &item));
    }
    let text = item.text(&country).await?;

    if laravel::config().app.env.is_local() {
        console.info(format!("Published successfully for {model}"));
        return Ok(SUCCESS);
    }
    match announce(&text).await {
        Ok(status) => {
            item.store_status(status).await?;
            console.info(format!("Published successfully for {model}"));
            Ok(SUCCESS)
        }
        Err(reason) => Ok(fail_run(
            console,
            &format!("Failed to publish for {model}: {reason}"),
            &item,
        )),
    }
}

/// The PHP command's `localeForCountry`: German for Austria and Switzerland, Czech for Czechia,
/// the country's own language where a translation file exists, the fallback language otherwise.
fn note_locale(country: &str, fallback: &str) -> String {
    let locale = match country {
        "at" | "ch" => "de",
        "cz" => "cs",
        other => other,
    };

    match localization::LOCALES.contains(&locale) {
        true => locale.to_owned(),
        false => fallback.to_owned(),
    }
}

/// `failRun`: the reason on the console and as a warning in the log, which the scheduler's own
/// output never reaches.
fn fail_run(console: &mut Console, message: &str, item: &Item) -> u8 {
    let message = php::trim(message);
    console.error(message);
    tracing::warn!(
        command = "nostr:publish",
        model = item.class(),
        id = item.id(),
        "{message}"
    );

    FAILURE
}

/// Sign and send the note; noscl's report lines when at least one relay accepted it.
async fn announce(text: &str) -> Result<String, &'static str> {
    let config = laravel::config().section::<NostrConfig>().clone();
    let keys = match php::truthy(config.note_key.as_deref()) {
        None => return Err("NOSTR_NOTE_NSEC is not set."),
        Some(secret) => {
            parse_keys(secret).ok_or("NOSTR_NOTE_NSEC could not be decoded as an nsec or hex private key.")?
        }
    };
    let payload = Payload {
        kind: KIND_TEXT_NOTE,
        tags: Vec::new(),
        content: text.to_owned(),
    };
    let event = sign(&payload, unix_seconds(laravel::now().timestamp()), &keys);
    let relays = outbox::write_relays(&keys.public_key(), &config, config.note_relays()).await;
    let deliveries = relay::publish(&event, &relays, RELAY_TIMEOUT).await;
    if !relay::any_accepted(&deliveries) {
        return Err("no relay accepted the note.");
    }

    let sent = deliveries
        .iter()
        .filter(|delivery| delivery.sent)
        .map(|delivery| format!("Sent event {} to '{}'.", event.id, delivery.relay));
    let outcomes = deliveries.iter().map(|delivery| match delivery.accepted {
        true => format!("Seen {} on '{}'.", event.id, delivery.relay),
        false => format!("Failed to send event {} to '{}'.", event.id, delivery.relay),
    });

    Ok(sent.chain(outcomes).collect::<Vec<_>>().join("\n"))
}

enum Item {
    Course(Course),
    CourseEvent(CourseEvent),
    Meetup(Meetup),
    MeetupEvent(MeetupEvent),
}

/// The newest unannounced item of the model, as the PHP command's query picks it.
async fn next(model: &str) -> laravel::Result<Option<Item>> {
    let now = laravel::now().timestamp();

    Ok(match model {
        "Course" => Course::query()
            .with(Course::lecturer)
            .filter(Course::nostr_status.is_null())
            .order_by(Course::created_at.desc())
            .order_by(Course::id.desc())
            .first()
            .await?
            .map(Item::Course),
        "CourseEvent" => CourseEvent::query()
            .with(CourseEvent::course.with(Course::lecturer))
            .filter(CourseEvent::nostr_status.is_null() & CourseEvent::from.gt(now))
            .order_by(CourseEvent::created_at.desc())
            .order_by(CourseEvent::id.desc())
            .first()
            .await?
            .map(Item::CourseEvent),
        "Meetup" => Meetup::query()
            .with(Meetup::city.with(City::country))
            .filter(Meetup::nostr_status.is_null())
            .order_by(Meetup::created_at.desc())
            .order_by(Meetup::id.desc())
            .first()
            .await?
            .map(Item::Meetup),
        "MeetupEvent" => MeetupEvent::query()
            .with(MeetupEvent::meetup.with(Meetup::city.with(City::country)))
            .filter(
                MeetupEvent::nostr_status.is_null()
                    & MeetupEvent::start.gt(now)
                    & MeetupEvent::start.le(now + 168.hours()),
            )
            .order_by(MeetupEvent::created_at.desc())
            .order_by(MeetupEvent::id.desc())
            .first()
            .await?
            .map(Item::MeetupEvent),
        _ => None,
    })
}

impl Item {
    fn supports(model: &str) -> bool {
        matches!(model, "Course" | "CourseEvent" | "Meetup" | "MeetupEvent")
    }

    /// The PHP model's class name, as the log names it.
    fn class(&self) -> &'static str {
        match self {
            Self::Course(_) => "App\\Models\\Course",
            Self::CourseEvent(_) => "App\\Models\\CourseEvent",
            Self::Meetup(_) => "App\\Models\\Meetup",
            Self::MeetupEvent(_) => "App\\Models\\MeetupEvent",
        }
    }

    fn id(&self) -> i64 {
        match self {
            Self::Course(course) => course.id,
            Self::CourseEvent(event) => event.id,
            Self::Meetup(meetup) => meetup.id,
            Self::MeetupEvent(event) => event.id,
        }
    }

    fn text_key(&self) -> &'static str {
        match self {
            Self::Course(_) => "nostr.course_text",
            Self::CourseEvent(_) => "nostr.course_event_text",
            Self::Meetup(_) => "nostr.meetup_text",
            Self::MeetupEvent(_) => "nostr.meetup_event_text",
        }
    }

    /// Lowercase, because the domain, the timezone and the language are all keyed that way. A
    /// lecturer has no country, so courses always speak German.
    fn country_code(&self) -> String {
        match self {
            Self::Meetup(meetup) => meetup.city.country.code.to_lowercase(),
            Self::MeetupEvent(event) => event.meetup.city.country.code.to_lowercase(),
            Self::Course(_) | Self::CourseEvent(_) => DEFAULT_COUNTRY.to_owned(),
        }
    }

    async fn text(&self, country: &str) -> laravel::Result<String> {
        let url = self.url(country);
        let from = self.from();
        match self {
            Self::CourseEvent(event) => course_text(self.text_key(), &from, &event.course, &url).await,
            Self::Course(course) => course_text(self.text_key(), &from, course, &url).await,
            Self::MeetupEvent(event) => {
                // The event's own title leads the date line, so the translated templates stay as
                // they are and an untitled event's note is unchanged.
                let start = match event.own_title() {
                    Some(title) => format!("{title} — {}", local_start(event.start, country)),
                    None => local_start(event.start, country),
                };
                let location = event.location.as_deref().unwrap_or_default();
                localization::trans_with(
                    self.text_key(),
                    &[
                        ("from", &from),
                        ("start", &start),
                        ("location", location),
                        ("url", &url),
                    ],
                )
                .await
            }
            Self::Meetup(_) => localization::trans_with(self.text_key(), &[("from", &from), ("url", &url)]).await,
        }
    }

    /// Who the note credits: the lecturer's npub or name, the meetup's name and npub.
    fn from(&self) -> String {
        let lecturer = |course: &Course| match php::truthy(course.lecturer.nostr.as_deref()) {
            Some(npub) => format!("@{npub}"),
            None => course.lecturer.name.clone(),
        };
        let meetup = |meetup: &Meetup| match php::truthy(meetup.nostr.as_deref()) {
            Some(npub) => format!("{} @{npub}", meetup.name),
            None => meetup.name.clone(),
        };

        match self {
            Self::Course(course) => lecturer(course),
            Self::CourseEvent(event) => lecturer(&event.course),
            Self::Meetup(item) => meetup(item),
            Self::MeetupEvent(event) => meetup(&event.meetup),
        }
    }

    /// The landing page on the country's portal domain.
    fn url(&self, country: &str) -> String {
        let origin = format!("{}://{}", scheme(), domain(country));
        let country = php::route_parameter(country);
        let meetup = |meetup: &Meetup| format!("{origin}/{country}/meetup/{}", php::route_parameter(&meetup.slug));

        match self {
            Self::Course(course) => format!("{origin}/{country}/course/{}", course.id),
            Self::CourseEvent(event) => format!("{origin}/{country}/course/{}", event.course_id),
            Self::Meetup(item) => meetup(item),
            Self::MeetupEvent(event) => format!("{}/event/{}", meetup(&event.meetup), event.id),
        }
    }

    /// Saved like the PHP model: the text normalised, `updated_at` moved and the change recorded;
    /// a meetup event also moves its meetup's activity, as the event observer did. The change feed
    /// has no course resource yet, so a course's change goes unrecorded.
    async fn store_status(self, status: String) -> laravel::Result<()> {
        match self {
            Self::Course(mut course) => {
                let (name, description) = (course.name.squish(), normalised_prose(course.description.as_deref()));
                update!(course {
                    nostr_status: Some(status),
                    name: name,
                    description: description,
                })
                .await?;
            }
            Self::CourseEvent(mut event) => {
                update!(event {
                    nostr_status: Some(status)
                })
                .await?;
            }
            Self::Meetup(mut meetup) => {
                let (name, intro) = normalised_meetup_text(&meetup);
                update!(meetup {
                    nostr_status: Some(status),
                    name: name,
                    intro: intro,
                })
                .await?;
                changes::meetup(&meetup, Action::Updated, None).await?;
            }
            Self::MeetupEvent(mut event) => {
                update!(event {
                    nostr_status: Some(status)
                })
                .await?;
                changes::meetup_event(&event, Action::Updated, None, None).await?;
                if let Some(mut meetup) = Meetup::find(event.meetup_id).await? {
                    meetup.recalculate_activity(None).await?;
                }
            }
        }

        Ok(())
    }
}

async fn course_text(key: &str, from: &str, course: &Course, url: &str) -> laravel::Result<String> {
    let description = course.description.as_deref().unwrap_or_default();
    localization::trans_with(
        key,
        &[
            ("from", from),
            ("name", &course.name),
            ("description", description),
            ("url", url),
        ],
    )
    .await
}

/// `Carbon::asDateTime()` in the country's timezone: `2026-12-14 19:30 (CET)`.
fn local_start(start: Timestamp, country: &str) -> String {
    let zone = TimeZone::get(timezone(country)).unwrap_or(TimeZone::UTC);

    start
        .to_zoned_datetime(zone)
        .strftime("%Y-%m-%d %H:%M (%Z)")
        .to_string()
}

fn timezone(country: &str) -> &'static str {
    match country {
        "nl" => "Europe/Amsterdam",
        "hu" => "Europe/Budapest",
        "pl" => "Europe/Warsaw",
        "es" => "Europe/Madrid",
        "pt" => "Europe/Lisbon",
        "lv" => "Europe/Riga",
        _ => "Europe/Berlin",
    }
}

fn domain(country: &str) -> &'static str {
    match country {
        "nl" => "portal.eenentwintig.net",
        "hu" => "portal.huszonegy.world",
        "pl" => "portal.dwadziesciajeden.pl",
        _ => "portal.einundzwanzig.space",
    }
}

/// `URL::useOrigin` keeps the request's scheme, which production forces to `https`.
fn scheme() -> String {
    let base = crate::http::url::to("/");

    base.split_once("://").map_or("https", |(scheme, _)| scheme).to_owned()
}
