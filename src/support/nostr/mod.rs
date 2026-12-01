pub mod calendar;
pub mod geohash;
mod php;
pub mod timezone;
pub mod topics;

use sha2::{Digest, Sha256};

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
        let mut json = format!("[{},[", self.kind);
        for (index, tag) in self.tags.iter().enumerate() {
            if index > 0 {
                json.push(',');
            }
            json.push('[');
            for (index, value) in tag.iter().enumerate() {
                if index > 0 {
                    json.push(',');
                }
                php::push_json_string(&mut json, value);
            }
            json.push(']');
        }
        json.push_str("],");
        php::push_json_string(&mut json, &self.content);
        json.push(']');

        json
    }

    fn tag(&mut self, values: &[&str]) {
        self.tags.push(values.iter().map(|value| (*value).to_owned()).collect());
    }
}
