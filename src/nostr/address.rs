//! `App\Support\NostrCalendarAddress`: the NIP-19 `naddr` of a published calendar or date, and
//! the clients that show it.

use bech32::{Bech32, Hrp};
use serde::Serialize;

pub const KIND_CALENDAR: u32 = 31924;

/// What `<x-nostr-calendar-address>` shows for a record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum AddressState {
    Published {
        kind: u32,
        naddr: String,
        viewers: Vec<Viewer>,
        relays: Vec<String>,
    },
    /// Publishing is on and nothing went out yet: never a placeholder that looks like an address.
    #[serde(rename_all = "camelCase")]
    Pending { target_relays: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Viewer {
    pub label: &'static str,
    pub url: String,
}

/// The address of a stored `nostr_coordinate`, the pending state when the meetup publishes but
/// nothing exists yet, and `None` otherwise. A stored address stays visible after publishing is
/// switched off: a relay can't take an event back.
pub fn state(coordinate: Option<&str>, publishing_enabled: bool, relays: Vec<String>) -> Option<AddressState> {
    match coordinate.and_then(|coordinate| Address::parse(coordinate, relays.clone())) {
        Some(address) => Some(address.published()),
        None if publishing_enabled => Some(AddressState::Pending { target_relays: relays }),
        None => None,
    }
}

/// `timeBasedEventCoordinate`: the stored coordinate, trimmed, when it is a well-formed address of
/// a kind 31923 date, the `nostr_address` of the public event payloads. A calendar's is `None`.
pub fn time_based_event_coordinate(coordinate: Option<&str>) -> Option<String> {
    let coordinate = crate::php::trim(coordinate?);
    Address::parse(coordinate, Vec::new())?;
    let kind = coordinate.split(':').next()?;

    (crate::php::int_cast(kind) == i64::from(super::calendar::KIND_TIME_BASED_EVENT)).then(|| coordinate.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    kind: u32,
    pubkey: [u8; 32],
    d_tag: String,
    relays: Vec<String>,
}

impl Address {
    /// `kind:pubkey-hex:d-tag`; anything else is no address.
    pub fn parse(coordinate: &str, relays: Vec<String>) -> Option<Self> {
        let mut parts = crate::php::trim(coordinate).splitn(3, ':');
        let (kind, pubkey, d_tag) = (parts.next()?, parts.next()?, parts.next()?);

        let lowercase_hex = pubkey.len() == 64 && pubkey.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        if !lowercase_hex || d_tag.is_empty() || kind.is_empty() || !kind.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }

        Some(Self {
            // The TLV keeps the low 32 bits, as `fromIntegerToBytes` did.
            kind: kind.parse::<u64>().ok()? as u32,
            pubkey: hex::decode(pubkey).ok()?.try_into().ok()?,
            d_tag: d_tag.to_owned(),
            relays,
        })
    }

    /// The bech32 `naddr`: TLV 0 the d-tag, 1 each relay, 2 the author, 3 the kind.
    pub fn naddr(&self) -> String {
        let mut tlv = Vec::new();
        let mut entry = |kind: u8, value: &[u8]| {
            tlv.extend([kind, value.len() as u8]);
            tlv.extend_from_slice(value);
        };
        entry(0, &php_utf8_bytes(&self.d_tag));
        for relay in &self.relays {
            entry(1, &php_utf8_bytes(relay));
        }
        entry(2, &self.pubkey);
        entry(3, &self.kind.to_be_bytes());

        bech32::encode::<Bech32>(Hrp::parse_unchecked("naddr"), &tlv).expect("a naddr fits bech32's length limit")
    }

    fn published(self) -> AddressState {
        let naddr = self.naddr();
        let mut viewers = vec![viewer("mynostr.app", "https://mynostr.app/", &naddr)];
        if self.kind == KIND_CALENDAR {
            viewers.push(viewer("letsmiti.app", "https://letsmiti.app/calendar/", &naddr));
        } else {
            viewers.push(viewer("plektos.app", "https://plektos.app/", &naddr));
            viewers.push(viewer("letsmiti.app", "https://letsmiti.app/event/", &naddr));
        }
        viewers.push(viewer("njump.me", "https://njump.me/", &naddr));

        AddressState::Published {
            kind: self.kind,
            naddr,
            viewers,
            relays: self.relays,
        }
    }
}

fn viewer(label: &'static str, base: &str, naddr: &str) -> Viewer {
    Viewer {
        label,
        url: format!("{base}{naddr}"),
    }
}

/// `array_map('ord', mb_str_split($utf8))`: the first UTF-8 byte of every character. Wrong for
/// anything beyond ASCII, but it is what the published addresses carry.
fn php_utf8_bytes(text: &str) -> Vec<u8> {
    text.chars()
        .map(|character| character.to_string().as_bytes()[0])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calendar_address_matches_the_php_encoding() {
        let coordinate = format!("31924:{}:einundzwanzig-muenster", "ab".repeat(32));
        let relays = vec!["wss://nos.lol".to_owned(), "wss://relay.damus.io".to_owned()];

        let address = Address::parse(&coordinate, relays).unwrap();

        assert_eq!(
            address.naddr(),
            "naddr1qqtx26tww4hxg7nhv9h856t894kh2etwwd6x2uspp4mhxue69uhkummn9ekx7mqpz3mhxue69uhhyetvv9ujuerpd46hxtnfdupzp2at4w46h2at4w46h2at4w46h2at4w46h2at4w46h2at4w46h2atqvzqqqruksx5v55d"
        );
    }

    #[test]
    fn a_non_ascii_d_tag_keeps_the_first_byte_of_each_character() {
        let coordinate = format!("31923:{}:ä-1", "0f".repeat(32));

        let address = Address::parse(&coordinate, Vec::new()).unwrap();

        assert_eq!(
            address.naddr(),
            "naddr1qqpuxtf3qgsq7rc0pu8s7rc0pu8s7rc0pu8s7rc0pu8s7rc0pu8s7rc0pu8s7rcrqsqqql9nffjkql"
        );
    }

    #[test]
    fn a_malformed_coordinate_is_no_address() {
        let pubkey = "ab".repeat(32);
        for coordinate in [
            String::new(),
            format!("31924:{pubkey}"),
            format!("31924:{pubkey}:"),
            format!("x:{pubkey}:d"),
            format!("31924:{}:d", "AB".repeat(32)),
        ] {
            assert_eq!(Address::parse(&coordinate, Vec::new()), None, "{coordinate}");
        }
    }

    #[test]
    fn publishing_without_an_address_is_pending() {
        let relays = vec!["wss://nos.lol".to_owned()];

        assert_eq!(
            state(None, true, relays.clone()),
            Some(AddressState::Pending {
                target_relays: relays.clone()
            })
        );
        assert_eq!(state(None, false, relays), None);
    }
}
