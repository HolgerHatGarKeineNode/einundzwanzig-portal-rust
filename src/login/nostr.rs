//! The PHP app's `NostrLogin`: a kind-22242 event (NIP-42 shape) that carries the server's
//! challenge in a `challenge` tag, signed by the user's key, logs in the user of its npub.

use bech32::{Bech32, Hrp};
use k256::schnorr::{Signature, VerifyingKey};
use laravel::cache;
use laravel::http::client::reqwest;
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

    if php::cast::int_leading_digits(kind) != Some(LOGIN_KIND) || expected_challenge.is_empty() {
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
        (tag.first()?.as_str()? == "challenge").then(|| tag.get(1).map(php::cast::json_string).unwrap_or_default())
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

    let created_at = php::cast::int_leading_digits(created_at).ok_or(Rejected)?;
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
    let content = php::cast::json_string(content);
    let serialized = php::json::encode(&json!([0, pubkey, created_at, LOGIN_KIND, tags, content]));
    if hex::encode(Sha256::digest(serialized)) != *id {
        return Err(Rejected);
    }
    if !verify_signature(pubkey, sig, id) {
        return Err(Rejected);
    }

    npub(pubkey).ok_or(Rejected)
}

/// What the first NIP-42 `relay` tag of a login event says about whom it was signed for. A
/// kind-22242 event with a `challenge` tag is exactly a relay AUTH, which many clients sign
/// unasked: a relay that passes our challenge on as its own would get back a login for us,
/// unless the event has to name the portal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relay {
    /// No `relay` tag: the released apps' events, and the login page's before it named the portal.
    Missing,
    /// One of the portal's own hosts.
    Portal(String),
    /// Any other host; empty when the tag names no URL with a host.
    Foreign(String),
}

pub fn relay(event: &Value) -> Relay {
    let tag = event.get("tags").and_then(Value::as_array).and_then(|tags| {
        tags.iter()
            .filter_map(Value::as_array)
            .find(|tag| tag.first().and_then(Value::as_str) == Some("relay"))
    });
    let Some(tag) = tag else {
        return Relay::Missing;
    };

    let host = tag
        .get(1)
        .and_then(Value::as_str)
        .and_then(|url| reqwest::Url::parse(url).ok())
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default();
    let is_app_host =
        || reqwest::Url::parse(&laravel::config().app.url).is_ok_and(|url| url.host_str() == Some(host.as_str()));

    if !host.is_empty() && (crate::localization::is_portal_host(&host) || is_app_host()) {
        Relay::Portal(host)
    } else {
        Relay::Foreign(host)
    }
}

/// The app sign-ins take events the apps build themselves, and no released app is known to add a
/// `relay` tag, so none is required there. A `relay` tag is logged (its host and the tag names,
/// nothing else of the event), and a foreign one refused once `MOBILE_TOKEN_REJECT_FOREIGN_RELAY`
/// is set (docs/security/login-transition.md).
pub fn refuses_foreign_relay(event: &Value, endpoint: &str) -> bool {
    let (host, portal) = match relay(event) {
        Relay::Missing => return false,
        Relay::Portal(host) => (host, true),
        Relay::Foreign(host) => (host, false),
    };
    let tags: Vec<&str> = event
        .get("tags")
        .and_then(Value::as_array)
        .map(|tags| tags.iter().filter_map(|tag| tag.get(0)?.as_str()).collect())
        .unwrap_or_default();
    tracing::warn!(endpoint, host, portal, tags = ?tags, "mobile_token_relay_tag");

    !portal
        && laravel::config()
            .section::<crate::config::login::LoginConfig>()
            .mobile_token_reject_foreign_relay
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

/// `NostrLogin::findOrCreateUser`: the user of the npub, else a new one for it.
pub async fn find_or_create_user(npub: &str) -> laravel::Result<User> {
    if let Some(user) = User::query().filter(User::nostr.eq(npub)).first().await? {
        return Ok(user);
    }

    let email = format!("{}@portal.einundzwanzig.space", super::lnurl::last_chars(npub, 12));
    User::create_for_login(&email, None, Some(npub)).await
}
