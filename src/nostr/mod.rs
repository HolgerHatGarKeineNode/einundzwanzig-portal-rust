//! Nostr: the NIP-52 calendar the PHP app publishes, rebuilt byte for byte so both apps agree on
//! every stored `nostr_payload_hash`, and the keys, signatures and relay client that publish it.

pub mod address;
pub mod calendar;
pub mod event;
pub mod geohash;
pub mod outbox;
pub mod relay;
pub mod rsvp;
pub mod timezone;
pub mod topics;

use sha2::{Digest, Sha256};

use crate::php;

/// The part of a Nostr event a reader sees: kind, tags and content, without clock, key or signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payload {
    pub kind: u32,
    pub tags: Vec<Vec<String>>,
    pub content: String,
}

impl Payload {
    /// The `nostr_payload_hash` the PHP app stores: SHA-256 over the JSON of `[kind, tags, content]`.
    pub fn fingerprint(&self) -> String {
        hex::encode(Sha256::digest(self.to_json()))
    }

    /// `[kind, tags, content]` exactly as PHP's `NostrPayloadFingerprint` encodes it.
    pub fn to_json(&self) -> String {
        php::json::encode(&(self.kind, &self.tags, &self.content))
    }

    fn tag(&mut self, values: &[&str]) {
        self.tags.push(values.iter().map(|value| (*value).to_owned()).collect());
    }
}
