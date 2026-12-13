//! `nostr:relay-list`: the publishing key's NIP-65 relay list (kind 10002) and NIP-17 DM relays
//! (kind 10050), and with `--force` their replacement. Every publishing command follows the
//! 10002, so a dead relay in it costs every event a copy.

use std::time::Duration;

use laravel::console::{Console, command};
use nostr::event::Event;
use nostr::key::Keys;

use super::nip52::{UNDECODABLE_KEY, now};
use super::{FAILURE, INVALID, SUCCESS};
use crate::config::services::NostrConfig;
use crate::nostr::event::sign;
use crate::nostr::outbox::{self, KIND_DM_RELAYS, KIND_RELAY_LIST, RelayList};
use crate::nostr::{Payload, relay};
use crate::php;

const PUBLISH_TIMEOUT: Duration = Duration::from_secs(10);

/// Show the publishing key's outbox, inbox and DM relays; with --force, publish new ones.
#[command("nostr:relay-list")]
async fn relay_list(
    /// A relay for the new kind 10002, read and written; repeat for each.
    #[arg(long = "relay")]
    relays: Vec<String>,
    /// A relay for the new kind 10050; repeat for each.
    #[arg(long = "dm-relay")]
    dm_relays: Vec<String>,
    /// Sign and publish; without it the command only shows what would change.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let config = laravel::config().section::<NostrConfig>().clone();
    let Some(secret) = php::truthy(config.publisher_key.as_deref()) else {
        console.error("NOSTR_PUBLISHER_NSEC ist nicht gesetzt.");
        return Ok(FAILURE);
    };
    let Some(keys) = crate::nostr::event::parse_keys(secret) else {
        console.error(UNDECODABLE_KEY);
        return Ok(FAILURE);
    };
    let relays = relay::normalise_list(&relays);
    let dm_relays = relay::normalise_list(&dm_relays);
    if let Some(invalid) = relays.iter().chain(&dm_relays).find(|url| !outbox::is_relay_url(url)) {
        console.error(format!("Not a relay URL: {invalid}"));
        return Ok(INVALID);
    }

    let author = keys.public_key();
    let lookup = config.lookup_relays();
    let found = outbox::newest_answered(&author, KIND_RELAY_LIST, &lookup).await;
    let current = found.event;
    let current_list = current.as_ref().map(RelayList::from_event).unwrap_or_default();
    let dm_lookup = relay::normalise_list(&[lookup.clone(), current_list.write.clone()].concat());
    let found_dm = outbox::newest_answered(&author, KIND_DM_RELAYS, &dm_lookup).await;
    let current_dm = found_dm.event;
    let current_dm_relays = current_dm.as_ref().map(outbox::dm_relays).unwrap_or_default();

    let new_list = RelayList {
        write: relays.clone(),
        read: relays.clone(),
    };
    let lines = |urls: &[String]| match urls.is_empty() {
        true => "—".to_owned(),
        false => urls.join("\n"),
    };
    let new_or_kept = |new: &[String], kept: &[String]| match new.is_empty() {
        true => format!("(unchanged)\n{}", lines(kept)),
        false => lines(new),
    };
    console.table(
        ["List", "Now", "New"],
        [
            [
                "Outbox (10002 write)".to_owned(),
                lines(&current_list.write),
                new_or_kept(&new_list.write, &current_list.write),
            ],
            [
                "Inbox (10002 read)".to_owned(),
                lines(&current_list.read),
                new_or_kept(&new_list.read, &current_list.read),
            ],
            [
                "DM inbox (10050)".to_owned(),
                lines(&current_dm_relays),
                new_or_kept(&dm_relays, &current_dm_relays),
            ],
        ],
    );
    if relays.is_empty() && dm_relays.is_empty() {
        return Ok(SUCCESS);
    }
    if !force {
        console.info("Nothing was published; pass --force to sign and publish the new lists.");
        return Ok(SUCCESS);
    }
    if !found.answered || !found_dm.answered {
        console.error("No relay answered the lookup, so the current lists are unknown; nothing was published.");
        return Ok(FAILURE);
    }
    if let Some(dated) = [&current, &current_dm]
        .into_iter()
        .flatten()
        .find(|event| too_far_ahead(event))
    {
        console.error(format!(
            "The current kind {} is dated {} s ahead; a replacement would have to be too. Nothing was published.",
            dated.kind.as_u16(),
            created_at(dated) - now()
        ));
        return Ok(FAILURE);
    }

    // The old relays get the new list too, so no reader is left with the dead one.
    let targets = relay::normalise_list(
        &[
            lookup,
            current_list.write.clone(),
            current_list.read.clone(),
            current_dm_relays,
            relays.clone(),
            dm_relays.clone(),
        ]
        .concat(),
    );
    let outbox_relays = match relays.is_empty() {
        true => current_list.write.clone(),
        false => relays.clone(),
    };
    let mut exit = SUCCESS;
    if !relays.is_empty() {
        let event = replacement(KIND_RELAY_LIST, new_list.tags(), current.as_ref(), &keys);
        exit = exit.max(publish(console, "10002", &event, &targets, &relays).await);
        if exit == SUCCESS {
            outbox::remember(&author, &new_list).await;
        }
    }
    if !dm_relays.is_empty() {
        // Senders look the 10050 up in the outbox; a DM relay may refuse anything but gift wraps.
        let tags = dm_relays
            .iter()
            .map(|url| vec!["relay".to_owned(), url.clone()])
            .collect();
        let event = replacement(KIND_DM_RELAYS, tags, current_dm.as_ref(), &keys);
        exit = exit.max(publish(console, "10050", &event, &targets, &outbox_relays).await);
    }

    Ok(exit)
}

/// NIP-01 relays may refuse an event dated further ahead than this.
const MAX_AHEAD_SECONDS: i64 = 900;

fn created_at(event: &Event) -> i64 {
    i64::try_from(event.created_at.as_secs()).unwrap_or(i64::MAX)
}

fn too_far_ahead(event: &Event) -> bool {
    created_at(event) > now() + MAX_AHEAD_SECONDS
}

/// A replaceable event that outranks `current` even when the clock lags behind it.
fn replacement(kind: u16, tags: Vec<Vec<String>>, current: Option<&Event>, keys: &Keys) -> Event {
    let created_at = current.map_or(0, |event| created_at(event) + 1);
    let payload = Payload {
        kind: u32::from(kind),
        tags,
        content: String::new(),
    };

    sign(&payload, now().max(created_at), keys)
}

/// Fails unless every relay in `required` took it: a list missing where readers look is not found.
async fn publish(console: &mut Console, label: &str, event: &Event, targets: &[String], required: &[String]) -> u8 {
    let deliveries = relay::publish(event, targets, PUBLISH_TIMEOUT).await;
    console.table(
        ["Relay", &format!("{label} accepted"), "Message"],
        deliveries.iter().map(|delivery| {
            [
                delivery.relay.clone(),
                if delivery.accepted { "yes" } else { "no" }.to_owned(),
                delivery.message.clone(),
            ]
        }),
    );
    let missing: Vec<&String> = required
        .iter()
        .filter(|url| {
            !deliveries
                .iter()
                .any(|delivery| delivery.accepted && &delivery.relay == *url)
        })
        .collect();
    if missing.is_empty() {
        console.info(format!("Published kind {label} as {}.", event.id.to_hex()));
        return SUCCESS;
    }
    console.error(format!(
        "Kind {label} did not reach: {}",
        missing.iter().map(|url| url.as_str()).collect::<Vec<_>>().join(", ")
    ));

    FAILURE
}
