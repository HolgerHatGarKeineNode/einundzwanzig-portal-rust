//! The key the portal signs with and the events it signs, on rust-nostr's keys, NIP-01 ids and
//! BIP-340 signatures.

use nostr::event::{Event, Kind, SignEvent, Tag, UnsignedEvent};
use nostr::key::{Keys, PublicKey, SecretKey};
use nostr::nips::nip19::{FromBech32, ToBech32};
use nostr::types::Timestamp;

use super::Payload;

/// A private key from configuration: swentel's `Key::convertToHex` reads an `nsec…` as bech32 and
/// anything else as hex. `None` for anything that is not a valid secp256k1 secret.
pub fn parse_keys(secret: &str) -> Option<Keys> {
    let secret = if secret.starts_with("nsec") {
        SecretKey::from_bech32(secret)
    } else {
        SecretKey::from_hex(secret)
    };

    secret.ok().map(Keys::new)
}

/// `nsec` (bech32) or `hex`, as `nostr:whoami` names the configured format without showing it.
pub fn key_format(secret: &str) -> &'static str {
    if secret.starts_with("nsec") {
        "nsec (bech32)"
    } else {
        "hex"
    }
}

pub fn npub(public_key: &PublicKey) -> String {
    let Ok(npub) = public_key.to_bech32();
    npub
}

/// The payload signed by `keys` at `created_at`.
pub fn sign(payload: &Payload, created_at: i64, keys: &Keys) -> Event {
    let kind = u16::try_from(payload.kind).expect("the portal publishes NIP-01 kinds only");
    let created_at = u64::try_from(created_at).expect("an event is never dated before 1970");
    let tags = payload
        .tags
        .iter()
        .map(|tag| Tag::parse(tag).expect("the portal builds no empty tag"));
    let unsigned = UnsignedEvent::new(
        keys.public_key(),
        Timestamp::from_secs(created_at),
        Kind::from_u16(kind),
        tags,
        payload.content.as_str(),
    );

    keys.sign_event(unsigned)
        .expect("a BIP-340 signature over a 32-byte id cannot fail")
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::*;

    fn payload(content: &str) -> Payload {
        Payload {
            kind: 1,
            tags: vec![vec!["t".into(), "bitcoin".into()]],
            content: content.into(),
        }
    }

    #[test]
    fn a_signed_event_verifies_and_a_changed_one_does_not() {
        let keys = Keys::generate();
        let event = sign(&payload("hallo \"welt\"\n"), 1_700_000_000, &keys);

        assert!(event.verify().is_ok());
        assert_eq!(event.pubkey, keys.public_key());
        assert_eq!(event.created_at.as_secs(), 1_700_000_000);

        let mut tampered = event.clone();
        tampered.content.push('!');
        assert!(tampered.verify().is_err());

        let mut forged = event;
        forged.pubkey = Keys::generate().public_key();
        assert!(forged.verify().is_err());
    }

    #[test]
    fn nsec_and_hex_name_the_same_key() {
        let keys = Keys::generate();
        let hex = keys.secret_key().to_secret_hex();
        let Ok(nsec) = keys.secret_key().to_bech32();

        let from_hex = parse_keys(&hex).unwrap();
        let from_nsec = parse_keys(&nsec).unwrap();

        assert_eq!(from_hex.public_key(), from_nsec.public_key());
        assert!(npub(&from_nsec.public_key()).starts_with("npub1"));
        assert_eq!(key_format(&nsec), "nsec (bech32)");
        assert_eq!(key_format(&hex), "hex");
    }

    #[test]
    fn malformed_keys_are_refused() {
        let npub = npub(&Keys::generate().public_key());
        for secret in ["", "nsec1", "zz", &"0".repeat(64), &"f".repeat(64), &npub] {
            assert!(parse_keys(secret).is_none(), "{secret}");
        }
    }

    /// NIP-01 keeps U+2028, U+2029 and `/` verbatim in the serialization the id hashes; swentel's
    /// `Sign::serializeEvent` escaped the line separators, so the PHP app's ids differ there.
    #[test]
    fn the_id_keeps_line_separators_and_slashes_verbatim() {
        let keys = Keys::generate();
        let event = sign(
            &Payload {
                kind: 1,
                tags: vec![],
                content: "a/b\u{2028}c\u{2029}d".into(),
            },
            1,
            &keys,
        );
        let serialized = format!(
            "[0,\"{}\",1,1,[],\"a/b\u{2028}c\u{2029}d\"]",
            keys.public_key().to_hex()
        );

        assert_eq!(event.id.to_bytes(), <[u8; 32]>::from(Sha256::digest(serialized)));
        assert!(event.verify().is_ok());
    }
}
