use std::collections::HashSet;

use bech32::Bech32;
use bech32::primitives::decode::CheckedHrpstring;
use laravel::cache;
use laravel::http::client;
use laravel::prelude::*;
use serde_json::Value;

use crate::models::{Meetup, User};

const MEMBERS_URL: &str = "https://verein.einundzwanzig.space/api/members";

/// Ids of the map meetups that have at least one EINUNDZWANZIG association member attached,
/// which is what gives a meetup a Nostr room. Port of the PHP app's `VereinMeetupGate`, fail-soft
/// like it: when the member API is unreachable, no meetup is gated.
pub async fn gated_meetup_ids() -> laravel::Result<Vec<i64>> {
    let year = laravel::now().format("%Y");

    cache::remember(&format!("verein.gated_ids.{year}"), 5.minutes(), async || {
        let user_ids = member_user_ids(&year).await?;

        if user_ids.is_empty() {
            return Ok(Vec::new());
        }

        Meetup::query()
            .filter(Meetup::visible_on_map.eq(true))
            .has_where(Meetup::users, User::id.is_in(user_ids))
            .pluck(Meetup::id)
            .await
    })
    .await
}

async fn member_user_ids(year: &str) -> laravel::Result<Vec<i64>> {
    let members = member_pubkeys(year).await?;

    if members.is_empty() {
        return Ok(Vec::new());
    }

    let users = User::query()
        .filter(!User::nostr.is_null() & User::nostr.ne(""))
        .get()
        .await?;

    Ok(users
        .into_iter()
        .filter(|user| {
            user.nostr
                .as_deref()
                .and_then(npub_to_hex)
                .is_some_and(|hex| members.contains(&hex))
        })
        .map(|user| user.id)
        .collect())
}

/// The members' hex pubkeys, preferring `pubkey` over a decoded `npub`.
async fn member_pubkeys(year: &str) -> laravel::Result<HashSet<String>> {
    let key = format!("verein.members.{year}");

    let members = match cache::get::<Value>(&key).await? {
        Some(members) => members,
        None => match fetch_members(year).await {
            Some(members) => {
                cache::put(&key, &members, 5.minutes()).await?;
                members
            }
            None => Value::Null,
        },
    };

    let entries: Vec<&Value> = match &members {
        Value::Array(list) => list.iter().collect(),
        Value::Object(map) => map.values().collect(),
        _ => Vec::new(),
    };

    Ok(entries
        .into_iter()
        .filter_map(|member| match member.get("pubkey").and_then(Value::as_str) {
            Some(pubkey) if !pubkey.trim().is_empty() => Some(pubkey.to_lowercase()),
            _ => member.get("npub").and_then(Value::as_str).and_then(npub_to_hex),
        })
        .collect())
}

async fn fetch_members(year: &str) -> Option<Value> {
    let response = client::get(format!("{MEMBERS_URL}/{year}"))
        .header("User-Agent", "curl/8.5.0")
        .timeout(8.seconds())
        .await
        .ok()?;

    if !response.successful() {
        return None;
    }

    response.json().ok()
}

/// Decodes an `npub1…` key to lowercase hex, rejecting what BIP-173 rejects.
fn npub_to_hex(npub: &str) -> Option<String> {
    if !npub.starts_with("npub1") || npub.len() > 90 {
        return None;
    }

    let decoded = CheckedHrpstring::new::<Bech32>(npub).ok()?;
    decoded.validate_segwit_padding().ok()?;

    Some(hex::encode(decoded.byte_iter().collect::<Vec<u8>>()))
}
