//! The PHP app's `MeetupLeaderController`: the leaders of one meetup, appointed and revoked by npub.

use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::meetups::find;
use crate::http::requests::{input, unauthorized};
use crate::localization::trans;
use crate::models::{Meetup, MeetupPolicy, User};
use crate::php::validate::{Rule, Validator};

#[derive(Serialize)]
pub struct Leader {
    id: i64,
    name: String,
    nostr: Option<String>,
    avatar: String,
    is_creator: bool,
}

/// `index`: only for whom may manage the leaders.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Json<Value>> {
    let meetup = find(&id).await?;
    if !MeetupPolicy::manage_leaders(&user, &meetup).await? {
        return Err(unauthorized());
    }

    Ok(Json(json!({ "data": leaders(&meetup).await? })))
}

/// `store`: the npub's account, created when it has none, becomes a leader.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let meetup = find(&id).await?;
    if !MeetupPolicy::manage_leaders(&user, &meetup).await? {
        return Err(unauthorized());
    }
    let input = input(&request);
    let npub = validate_npub(&input, "npub").await?;
    let target = crate::login::nostr::find_or_create_user(&npub).await?;
    if !MeetupPolicy::appoint_leader(&user, &meetup, &target).await? {
        return Err(unauthorized());
    }
    meetup.promote_leader(target.id).await?;

    Ok(Json(json!({ "data": leaders(&meetup).await? }))
        .into_response()
        .with_status(201))
}

/// `destroy`: the creator can't be revoked; anyone else stays a member.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((id, user_id)): Params<(String, String)>,
) -> laravel::Result<Json<Value>> {
    let meetup = find(&id).await?;
    let Ok(key) = user_id.parse::<i64>() else {
        return Err(laravel::abort(500));
    };
    let target = User::find(key)
        .await?
        .ok_or_else(|| crate::http::model_not_found("User", key))?;
    if !MeetupPolicy::manage_leaders(&user, &meetup).await? {
        return Err(unauthorized());
    }
    if meetup.created_by == Some(target.id) {
        return Err(laravel::abort_with(
            403,
            trans("Der Ersteller des Meetups kann nicht entzogen werden.").await?,
        ));
    }
    meetup.demote_leader(target.id).await?;

    Ok(Json(json!({ "data": leaders(&meetup).await? })))
}

/// `required|string` and `ValidNpub` on `field`, the trimmed npub when it passes.
pub(crate) async fn validate_npub(input: &Map<String, Value>, field: &str) -> laravel::Result<String> {
    let mut validator = Validator::new(input);
    let value = input.get(field).and_then(Value::as_str);
    validator.check(field, &[Rule::Required, Rule::String]).await?;
    // `ValidNpub` runs after a failed `string`, too; only a failed `required` stops the field.
    let present = input.get(field).is_some_and(|value| !value.is_null());
    if present && value.is_none_or(|npub| crate::verein::npub_to_hex(npub).is_none()) {
        validator.add(field, trans("Das ist kein gültiger npub.").await?);
    }
    validator.finish()?;

    Ok(value.unwrap_or_default().to_owned())
}

/// `leaders()` as the controller lists them: the creator first, each under their display name.
async fn leaders(meetup: &Meetup) -> laravel::Result<Vec<Leader>> {
    let anonymous = trans("Anonym").await?;
    let mut list = Vec::new();
    for leader in meetup.leader_list().await? {
        list.push(Leader {
            avatar: leader.profile_photo_url().await?,
            is_creator: meetup.created_by == Some(leader.id),
            id: leader.id,
            name: leader.display_name().unwrap_or_else(|| anonymous.clone()),
            nostr: leader.nostr,
        });
    }

    Ok(list)
}
