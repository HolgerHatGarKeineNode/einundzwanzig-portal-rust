//! The edit page's "Leader verwalten": `addLeader` by npub and `removeLeader`.

use laravel::prelude::*;

use super::meetup_forms::edit_url;
use crate::http::handlers::meetup_leadership::validate_npub;
use crate::http::pages::existing_country;
use crate::http::requests::input;
use crate::localization::trans;
use crate::models::{Meetup, MeetupPolicy, User};

/// `addLeader`: the npub's account, created when it has none, becomes a leader.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    meetup: Meetup,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    if !MeetupPolicy::manage_leaders(&user, &meetup).await? {
        return Err(laravel::abort(403));
    }
    let npub = validate_npub(&input(&request), "leaderNpub").await?;
    let target = crate::login::nostr::find_or_create_user(&npub).await?;
    if !MeetupPolicy::appoint_leader(&user, &meetup, &target).await? {
        return Err(laravel::abort(403));
    }
    meetup.promote_leader(target.id).await?;

    Ok(Redirect::to(edit_url(&country, &meetup)).with("leader_status", trans("Leader eingesetzt.").await?))
}

/// `removeLeader($userId)`: never the creator; the person stays a member.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    meetup: Meetup,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    if !MeetupPolicy::manage_leaders(&user, &meetup).await? {
        return Err(laravel::abort(403));
    }
    let Some(user_id) = request.route("user").and_then(|key| key.parse::<i64>().ok()) else {
        return Err(laravel::abort(404));
    };
    if meetup.created_by == Some(user_id) {
        return Err(laravel::abort_with(
            403,
            trans("Der Ersteller des Meetups kann nicht entzogen werden.").await?,
        ));
    }
    let target = User::find(user_id).await?.ok_or_else(|| laravel::abort(404))?;
    meetup.demote_leader(target.id).await?;

    Ok(Redirect::to(edit_url(&country, &meetup)).with("leader_status", trans("Leader entzogen.").await?))
}
