use std::collections::HashSet;

use bech32::Bech32;
use bech32::primitives::decode::CheckedHrpstring;
use laravel::cache;
use laravel::http::client;
use laravel::prelude::*;
use serde_json::Value;

use crate::models::{City, Meetup, MeetupUser, User};

const MEMBERS_URL: &str = "https://verein.einundzwanzig.space/api/members";

#[derive(Debug, thiserror::Error)]
#[error("the association's member API did not answer with members")]
struct MembersUnavailable;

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

/// The PHP app's `VereinMeetupGate::gatedMeetups`: the map meetups with association members
/// (or member leaders), each loaded with just those members.
pub async fn gated_meetups(leaders_only: bool) -> laravel::Result<Vec<Meetup>> {
    let user_ids = member_user_ids(&laravel::now().format("%Y")).await?;

    if user_ids.is_empty() {
        return Ok(Vec::new());
    }

    let members = || {
        let condition = User::id.is_in(user_ids.clone());
        if leaders_only {
            condition & MeetupUser::is_leader.eq(true)
        } else {
            condition
        }
    };

    Meetup::query()
        .filter(Meetup::visible_on_map.eq(true))
        .has_where(Meetup::users, members())
        .with((
            Meetup::city.with(City::country),
            Meetup::logo,
            Meetup::users.query(|users| users.filter(members())),
        ))
        .order_by(Meetup::id)
        .get()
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
    let members = cache::remember(&format!("verein.members.{year}"), 5.minutes(), async || {
        fetch_members(year).await
    })
    .await;

    // A failed fetch is not cached, so the next request asks the API again, as PHP's gate does.
    let members = match members {
        Ok(members) => members,
        Err(error) if error.is::<MembersUnavailable>() => Value::Null,
        Err(error) => return Err(error),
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

async fn fetch_members(year: &str) -> laravel::Result<Value> {
    let response = client::get(format!("{MEMBERS_URL}/{year}"))
        .header("User-Agent", "curl/8.5.0")
        .timeout(8.seconds())
        .await
        .map_err(|_| MembersUnavailable)?;

    if !response.successful() {
        return Err(MembersUnavailable.into());
    }

    Ok(response.json().map_err(|_| MembersUnavailable)?)
}

/// Decodes an `npub1…` key to lowercase hex, rejecting what BIP-173 rejects.
pub fn npub_to_hex(npub: &str) -> Option<String> {
    if !npub.starts_with("npub1") || npub.len() > 90 {
        return None;
    }

    let decoded = CheckedHrpstring::new::<Bech32>(npub).ok()?;
    decoded.validate_segwit_padding().ok()?;

    Some(hex::encode(decoded.byte_iter().collect::<Vec<u8>>()))
}
