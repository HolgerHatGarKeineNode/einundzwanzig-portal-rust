//! NIP-65, the outbox model. A key's kind 10002 names the relays it writes to (its outbox) and the
//! relays it reads mentions from (its inbox): readers look for its events in the outbox and send
//! replies and RSVPs to the inbox. The portal publishes every event to the outbox of the key that
//! signs it and reads the RSVPs to its calendar from that key's inbox. The configured relay lists
//! only find the relay list, and stand in for it while no relay answers with one.

use std::time::Duration;

use laravel::cache;
use laravel::prelude::*;
use nostr::event::{Event, Kind};
use nostr::filter::Filter;
use nostr::key::PublicKey;
use serde::{Deserialize, Serialize};

use crate::config::services::NostrConfig;
use crate::nostr::relay;

/// NIP-65's relay list.
pub const KIND_RELAY_LIST: u16 = 10002;
/// NIP-17's relays for direct messages.
pub const KIND_DM_RELAYS: u16 = 10050;

const LOOKUP_TIMEOUT: Duration = Duration::from_secs(8);

/// A key's outbox (`write`) and inbox (`read`), each relay once, in the list's order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayList {
    pub write: Vec<String>,
    pub read: Vec<String>,
}

impl RelayList {
    /// The `r` tags of a kind 10002: without a marker a relay is both read and written, a marker
    /// other than `read` or `write` names neither.
    pub fn from_event(event: &Event) -> Self {
        let mut list = Self::default();
        for tag in event.tags.iter() {
            let (url, marker) = match tag.as_slice() {
                [name, url] if name == "r" => (url, None),
                [name, url, marker, ..] if name == "r" => {
                    (url, Some(marker.as_str()).filter(|marker| !marker.is_empty()))
                }
                _ => continue,
            };
            let url = relay::normalise(url);
            if !is_relay_url(&url) {
                continue;
            }
            if matches!(marker, None | Some("write")) {
                push_once(&mut list.write, &url);
            }
            if matches!(marker, None | Some("read")) {
                push_once(&mut list.read, &url);
            }
        }

        list
    }

    /// The `r` tags that publish this list: unmarked for a relay in both, marked otherwise.
    pub fn tags(&self) -> Vec<Vec<String>> {
        let tag = |url: &str, marker: Option<&str>| {
            ["r", url]
                .into_iter()
                .chain(marker)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let both = |url: &String| self.write.contains(url) && self.read.contains(url);
        self.write
            .iter()
            .map(|url| tag(url, (!both(url)).then_some("write")))
            .chain(
                self.read
                    .iter()
                    .filter(|url| !self.write.contains(url))
                    .map(|url| tag(url, Some("read"))),
            )
            .collect()
    }
}

/// The relays of a NIP-17 kind 10050, each once.
pub fn dm_relays(event: &Event) -> Vec<String> {
    let mut relays = Vec::new();
    for tag in event.tags.iter() {
        if let [name, url, ..] = tag.as_slice()
            && name == "relay"
        {
            let url = relay::normalise(url);
            if is_relay_url(&url) {
                push_once(&mut relays, &url);
            }
        }
    }

    relays
}

/// The newest event of `kind` by `author` that any of the relays holds; ties go to the lowest id,
/// as NIP-01 keeps it for a replaceable event.
pub async fn newest(author: &PublicKey, kind: u16, relays: &[String]) -> Option<Event> {
    newest_answered(author, kind, relays).await.event
}

/// What `newest` found, and whether any relay answered completely: without one, a missing event
/// means nothing.
pub struct Found {
    pub event: Option<Event>,
    pub answered: bool,
}

pub async fn newest_answered(author: &PublicKey, kind: u16, relays: &[String]) -> Found {
    let filter = Filter::new().author(*author).kind(Kind::from(kind)).limit(1);
    let answers = relay::query_answered(relays, &filter, LOOKUP_TIMEOUT).await;
    let answered = answers.iter().any(|(_, answered)| *answered);
    let event = answers
        .into_iter()
        .flat_map(|(events, _)| events)
        .filter(|event| event.pubkey == *author && event.kind == Kind::from(kind))
        .max_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| b.id.cmp(&a.id)));

    Found { event, answered }
}

/// The key's relay list as the relays hold it now; kept for the pages, which name the outbox as
/// hints without asking a relay on every request.
pub async fn lookup(author: &PublicKey, config: &NostrConfig) -> Option<RelayList> {
    let list = newest(author, KIND_RELAY_LIST, &config.lookup_relays())
        .await
        .map(|event| RelayList::from_event(&event))?;
    remember(author, &list).await;

    Some(list)
}

/// Keep the key's relay list for the pages.
pub async fn remember(author: &PublicKey, list: &RelayList) {
    if let Err(error) = cache::put(&cache_key(author), list, 30.days()).await {
        tracing::warn!(%error, "Could not cache the Nostr relay list");
    }
}

/// Where the key's events go: its outbox as the relays hold it, else as last found, else `fallback`.
pub async fn write_relays(author: &PublicKey, config: &NostrConfig, fallback: Vec<String>) -> Vec<String> {
    let outbox = current(author, config).await.map(|list| list.write);
    or_fallback(outbox, fallback, "outbox")
}

/// Where others send the key RSVPs and replies: its inbox, or `fallback` while no relay list names one.
pub async fn read_relays(author: &PublicKey, config: &NostrConfig, fallback: Vec<String>) -> Vec<String> {
    let inbox = current(author, config).await.map(|list| list.read);
    or_fallback(inbox, fallback, "inbox")
}

/// A lookup that no relay answered keeps the list found last, rather than leaving the outbox.
async fn current(author: &PublicKey, config: &NostrConfig) -> Option<RelayList> {
    match lookup(author, config).await {
        Some(list) => Some(list),
        None => cache::get::<RelayList>(&cache_key(author)).await.ok().flatten(),
    }
}

/// The outbox as the last command run found it, or `fallback`; never asks a relay.
pub async fn cached_write_relays(author: Option<PublicKey>, fallback: Vec<String>) -> Vec<String> {
    let Some(author) = author else {
        return fallback;
    };
    match cache::get::<RelayList>(&cache_key(&author)).await {
        Ok(Some(list)) if !list.write.is_empty() => list.write,
        _ => fallback,
    }
}

fn or_fallback(relays: Option<Vec<String>>, fallback: Vec<String>, side: &str) -> Vec<String> {
    match relays {
        Some(relays) if !relays.is_empty() => relays,
        _ => {
            tracing::warn!(side, "No Nostr relay list found; using the configured relays");
            fallback
        }
    }
}

fn cache_key(author: &PublicKey) -> String {
    format!("nostr:relay-list:{}", author.to_hex())
}

pub fn is_relay_url(url: &str) -> bool {
    url.starts_with("wss://") || url.starts_with("ws://")
}

fn push_once(urls: &mut Vec<String>, url: &str) {
    if !urls.iter().any(|known| known == url) {
        urls.push(url.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use nostr::key::Keys;

    use super::*;
    use crate::nostr::Payload;
    use crate::nostr::event::sign;

    fn relay_list(tags: &[&[&str]]) -> Event {
        let payload = Payload {
            kind: u32::from(KIND_RELAY_LIST),
            tags: tags
                .iter()
                .map(|tag| tag.iter().map(|value| (*value).to_owned()).collect())
                .collect(),
            content: String::new(),
        };
        sign(&payload, 1_700_000_000, &Keys::generate())
    }

    #[test]
    fn an_unmarked_relay_is_both_outbox_and_inbox() {
        let event = relay_list(&[
            &["r", "wss://both.example/"],
            &["r", "wss://out.example", "write"],
            &["r", "wss://in.example", "read"],
            &["r", "wss://neither.example", "other"],
            &["r", "WSS://Empty.example", ""],
            &["r", "https://not-a-relay.example"],
            &["relay", "wss://wrong-tag.example"],
        ]);

        let list = RelayList::from_event(&event);

        assert_eq!(
            list.write,
            ["wss://both.example", "wss://out.example", "wss://empty.example"]
        );
        assert_eq!(
            list.read,
            ["wss://both.example", "wss://in.example", "wss://empty.example"]
        );
    }

    #[test]
    fn the_tags_round_trip() {
        let list = RelayList {
            write: vec!["wss://both.example".into(), "wss://out.example".into()],
            read: vec!["wss://both.example".into(), "wss://in.example".into()],
        };

        assert_eq!(
            list.tags(),
            [
                vec!["r", "wss://both.example"],
                vec!["r", "wss://out.example", "write"],
                vec!["r", "wss://in.example", "read"],
            ]
        );
        let tags = list.tags();
        let tags: Vec<Vec<&str>> = tags
            .iter()
            .map(|tag| tag.iter().map(String::as_str).collect())
            .collect();
        let tags: Vec<&[&str]> = tags.iter().map(Vec::as_slice).collect();
        assert_eq!(RelayList::from_event(&relay_list(&tags)), list);
    }
}
