//! The PHP app's `NostrLogin`: a kind-22242 event (NIP-42 shape) that carries the server's
//! challenge in a `challenge` tag, signed by the user's key, logs in the user of its npub.

use bech32::{Bech32, Hrp};
use k256::schnorr::{Signature, VerifyingKey};
use laravel::cache;
use laravel::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::CHALLENGE_TTL_SECONDS;
use crate::models::User;
use crate::php;

pub const LOGIN_KIND: i64 = 22242;

/// The session keys of the login page's NIP-07 challenge and its expiry (a Unix timestamp).
pub const SESSION_CHALLENGE: &str = "nostr_login_challenge";
pub const SESSION_CHALLENGE_EXPIRES_AT: &str = "nostr_login_challenge_expires_at";

/// The event was not a valid login for the challenge; PHP answers `auth.failed` on `email`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rejected;

/// `NostrLogin::issueChallenge`: a challenge for the app's NIP-55 flow, kept for five minutes.
pub async fn issue_challenge() -> laravel::Result<String> {
    let k1 = super::challenge();
    cache::put(&cache_key(&k1), true, CHALLENGE_TTL_SECONDS.seconds()).await?;

    Ok(k1)
}

/// `NostrLogin::consumeChallenge`: whether the challenge was issued and unused; it is used now.
pub async fn consume_challenge(k1: &str) -> laravel::Result<bool> {
    Ok(cache::pull::<bool>(&cache_key(k1)).await? == Some(true))
}

fn cache_key(k1: &str) -> String {
    format!("mobile:nostr:k1:{k1}")
}

/// `NostrLogin::verifyEvent`: the npub of the event's author, if the event is a kind-22242 login
/// for `expected_challenge`, at most five minutes off the clock, with a valid id and BIP-340
/// signature.
pub fn verify_event(event: &Value, expected_challenge: &str) -> Result<String, Rejected> {
    let Some(fields) = event.as_object() else {
        return Err(Rejected);
    };
    let field = |name: &str| fields.get(name).ok_or(Rejected);
    let (id, pubkey, created_at, kind, tags, content, sig) = (
        field("id")?,
        field("pubkey")?,
        field("created_at")?,
        field("kind")?,
        field("tags")?,
        field("content")?,
        field("sig")?,
    );

    if php_int(kind) != Some(LOGIN_KIND) || expected_challenge.is_empty() {
        return Err(Rejected);
    }

    // The first `challenge` tag decides; PHP iterates objects like lists.
    let tags_list: Vec<&Value> = match tags {
        Value::Array(tags) => tags.iter().collect(),
        Value::Object(tags) => tags.values().collect(),
        _ => return Err(Rejected),
    };
    let challenge = tags_list.iter().find_map(|tag| {
        let tag = tag.as_array()?;
        (tag.first()?.as_str()? == "challenge").then(|| tag.get(1).map(php_string).unwrap_or_default())
    });
    let matches = challenge.is_some_and(|challenge| {
        bool::from(subtle::ConstantTimeEq::ct_eq(
            expected_challenge.as_bytes(),
            challenge.as_bytes(),
        ))
    });
    if !matches {
        return Err(Rejected);
    }

    let created_at = php_int(created_at).ok_or(Rejected)?;
    let drift = laravel::now()
        .timestamp()
        .as_second()
        .checked_sub(created_at)
        .and_then(i64::checked_abs);
    if drift.is_none_or(|drift| drift > CHALLENGE_TTL_SECONDS) {
        return Err(Rejected);
    }

    // swentel/nostr-php `Event::verify` on the re-encoded event: string fields, tags of strings,
    // the NIP-01 id over `[0, pubkey, created_at, kind, tags, content]`, then the signature.
    let (Value::String(id), Value::String(pubkey), Value::String(sig)) = (id, pubkey, sig) else {
        return Err(Rejected);
    };
    let Value::Array(tags) = tags else {
        return Err(Rejected);
    };
    if !tags
        .iter()
        .all(|tag| tag.as_array().is_some_and(|values| values.iter().all(Value::is_string)))
    {
        return Err(Rejected);
    }
    let content = php_string(content);
    let serialized = php::json::encode(&json!([0, pubkey, created_at, LOGIN_KIND, tags, content]));
    if hex::encode(Sha256::digest(serialized)) != *id {
        return Err(Rejected);
    }
    if !verify_signature(pubkey, sig, id) {
        return Err(Rejected);
    }

    npub(pubkey).ok_or(Rejected)
}

/// BIP-340 over the 32-byte event id, as swentel's `SchnorrSignature::verify`.
fn verify_signature(pubkey: &str, sig: &str, id: &str) -> bool {
    let (Ok(pubkey), Ok(sig), Ok(id)) = (hex::decode(pubkey), hex::decode(sig), hex::decode(id)) else {
        return false;
    };
    let (Ok(key), Ok(signature)) = (VerifyingKey::from_slice(&pubkey), Signature::try_from(sig.as_slice())) else {
        return false;
    };

    key.verify_raw(&id, &signature).is_ok()
}

/// `convertPublicKeyToBech32`: the hex key as an `npub`.
pub fn npub(pubkey: &str) -> Option<String> {
    let bytes = hex::decode(pubkey).ok()?;

    bech32::encode::<Bech32>(Hrp::parse_unchecked("npub"), &bytes).ok()
}

/// PHP's `(int)` of a decoded JSON value, for the values a login event may carry.
fn php_int(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|float| float as i64)),
        Value::String(text) => Some(php::int(text.trim_start()).unwrap_or_else(|| leading_int(text))),
        Value::Bool(flag) => Some(i64::from(*flag)),
        Value::Null => Some(0),
        _ => None,
    }
}

/// `(int) "12abc"`: the leading integer of a non-numeric string, `0` without one.
fn leading_int(text: &str) -> i64 {
    let text = text.trim_start();
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let end = digits
        .bytes()
        .position(|byte| !byte.is_ascii_digit())
        .unwrap_or(digits.len());
    let sign = if text.starts_with('-') { "-" } else { "" };

    format!("{sign}{}", &digits[..end]).parse().unwrap_or(0)
}

/// PHP's `(string)` of a decoded JSON scalar.
fn php_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => "1".to_owned(),
        Value::Bool(false) | Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// `NostrLogin::findOrCreateUser`: the user of the npub, else a new one for it.
pub async fn find_or_create_user(npub: &str) -> laravel::Result<User> {
    if let Some(user) = User::query().filter(User::nostr.eq(npub)).first().await? {
        return Ok(user);
    }

    let email = format!("{}@portal.einundzwanzig.space", super::lnurl::last_chars(npub, 12));
    User::create_for_login(&email, None, Some(npub)).await
}
