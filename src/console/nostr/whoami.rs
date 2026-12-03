//! `nostr:whoami`: which identity publishes the calendar, and whether anything publishes at all.

use laravel::console::{Console, command};
use laravel::container::Inject;
use laravel::schedule::Schedule;
use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};

use super::nip52::UNDECODABLE_KEY;
use super::{FAILURE, SUCCESS};
use crate::config::services::NostrConfig;
use crate::models::{Meetup, MeetupEvent};
use crate::nostr::event::{key_format, npub, parse_keys};

#[derive(Serialize)]
struct Report {
    key_configured: bool,
    key_format: Option<&'static str>,
    npub: Option<String>,
    pubkey_hex: Option<String>,
    relays: Vec<String>,
    error: Option<&'static str>,
    publish_command_scheduled: bool,
    schema_ready: bool,
    meetups_opted_in: Option<u64>,
    meetups_published: Option<u64>,
    events_published: Option<u64>,
}

/// Show the portal Nostr publishing identity (npub, hex pubkey) and its relays. Read-only, never prints the private key.
#[command("nostr:whoami")]
async fn whoami(
    /// Output as JSON.
    #[arg(long)]
    json: bool,
    schedule: Inject<Schedule>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let config = laravel::config().section::<NostrConfig>().clone();
    let secret = config.publisher_key.as_deref().filter(|secret| !secret.is_empty());
    let public_key = secret.and_then(parse_keys).map(|keys| keys.public_key());
    let error = match (secret, public_key) {
        (None, _) => Some("NOSTR_PUBLISHER_NSEC ist nicht gesetzt."),
        (Some(_), None) => Some(UNDECODABLE_KEY),
        (Some(_), Some(_)) => None,
    };
    let schema_ready = schema_ready().await?;
    let counts = match schema_ready {
        true => Some(publishing_counts().await?),
        false => None,
    };

    let report = Report {
        key_configured: secret.is_some(),
        key_format: secret.map(key_format),
        npub: public_key.as_ref().map(npub),
        pubkey_hex: public_key.map(|public_key| public_key.to_hex()),
        relays: config.relays(),
        error,
        publish_command_scheduled: format!("{:?}", *schedule).contains("nostr:publish-calendar"),
        schema_ready,
        meetups_opted_in: counts.map(|[opted_in, _, _]| opted_in),
        meetups_published: counts.map(|[_, published, _]| published),
        events_published: counts.map(|[_, _, events]| events),
    };
    let exit = if report.error.is_none() { SUCCESS } else { FAILURE };

    if json {
        console.line(pretty_json(&report));
        return Ok(exit);
    }

    let unknown = |count: Option<u64>| count.map_or_else(|| "unknown".to_owned(), |count| count.to_string());
    let yes_no = |flag: bool| if flag { "yes" } else { "no" }.to_owned();
    let dash = |value: Option<String>| value.unwrap_or_else(|| "—".to_owned());
    console.table(
        ["Field", "Value"],
        [
            ["Key configured".to_owned(), yes_no(report.key_configured)],
            ["Key format".to_owned(), dash(report.key_format.map(str::to_owned))],
            ["npub".to_owned(), dash(report.npub.clone())],
            ["Public key (hex)".to_owned(), dash(report.pubkey_hex.clone())],
            [
                "Relays".to_owned(),
                dash((!report.relays.is_empty()).then(|| report.relays.join("\n"))),
            ],
            [
                "Publish command scheduled".to_owned(),
                yes_no(report.publish_command_scheduled),
            ],
            ["Meetups opted in".to_owned(), unknown(report.meetups_opted_in)],
            ["Meetups published".to_owned(), unknown(report.meetups_published)],
            ["Events published".to_owned(), unknown(report.events_published)],
        ],
    );
    if let Some(error) = report.error {
        console.error(error);
    }
    if !report.schema_ready {
        console.error("The nostr_coordinate / nostr_publishing_enabled columns are missing — run the migrations.");
    }
    if !report.publish_command_scheduled {
        console.warn("nostr:publish-calendar is not registered in the scheduler — nothing publishes automatically.");
    }

    Ok(exit)
}

/// Meetups opted in, meetups published and events published.
async fn publishing_counts() -> laravel::Result<[u64; 3]> {
    Ok([
        Meetup::query()
            .filter(Meetup::nostr_publishing_enabled.eq(true))
            .count()
            .await?,
        Meetup::query()
            .filter(Meetup::nostr_coordinate.is_not_null())
            .count()
            .await?,
        MeetupEvent::query()
            .filter(MeetupEvent::nostr_coordinate.is_not_null())
            .count()
            .await?,
    ])
}

async fn schema_ready() -> laravel::Result<bool> {
    for (table, column) in [
        ("meetups", "nostr_coordinate"),
        ("meetups", "nostr_publishing_enabled"),
        ("meetup_events", "nostr_coordinate"),
    ] {
        if !crate::login::merge::has_column(table, column).await? {
            return Ok(false);
        }
    }

    Ok(true)
}

/// `json_encode($data, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES)`: four spaces, and anything
/// beyond ASCII as `\uXXXX`.
fn pretty_json(value: &impl Serialize) -> String {
    let mut json = Vec::new();
    value
        .serialize(&mut Serializer::with_formatter(
            &mut json,
            PrettyFormatter::with_indent(b"    "),
        ))
        .expect("serializing into memory cannot fail");
    let json = String::from_utf8(json).expect("serde_json writes UTF-8");

    let mut escaped = String::with_capacity(json.len());
    for character in json.chars() {
        if character.is_ascii() {
            escaped.push(character);
        } else {
            for unit in character.encode_utf16(&mut [0; 2]) {
                escaped.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }

    escaped
}
