use laravel::prelude::*;
use serde_json::{Value, json};

use super::meetups::find;
use crate::http::requests::unauthorized;
use crate::http::resources::MeetupResource;
use crate::models::{Meetup, MeetupPolicy, User};

/// `MeetupController::mine`: the user's meetups by name, each with its `is_leader` flag.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let meetups = Meetup::query()
        .has_where(Meetup::users, User::id.eq(user.id))
        .with(Meetup::logo)
        .order_by(Meetup::name)
        .get()
        .await?;
    let led: Vec<i64> = Meetup::query()
        .has_where(Meetup::leaders, User::id.eq(user.id))
        .pluck(Meetup::id)
        .await?;

    let mut data = Vec::with_capacity(meetups.len());
    for meetup in &meetups {
        data.push(MeetupResource::with_pivot(meetup, led.contains(&meetup.id)).await?);
    }

    Ok(Json(json!({ "data": data })))
}

/// `MeetupController::mineShow`, bound by id.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Json<Value>> {
    let meetup = find(&id).await?;
    if !MeetupPolicy::view_mine(&user, &meetup).await? {
        return Err(unauthorized());
    }

    Ok(Json(json!({ "data": resource(meetup).await? })))
}

/// `MeetupController::addToMine`, bound by slug: `201` when the user joined, `200` when they belonged.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
) -> laravel::Result<Response> {
    let meetup = find_by_slug(&slug).await?;
    if !MeetupPolicy::add_to_mine(&user, &meetup) {
        return Err(unauthorized());
    }
    let status = if meetup.add_member(&user).await? { 201 } else { 200 };

    Ok(Json(json!({ "data": resource(meetup).await? }))
        .into_response()
        .with_status(status))
}

/// `MeetupController::removeFromMine`, bound by slug.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
) -> laravel::Result<Json<Value>> {
    let meetup = find_by_slug(&slug).await?;
    if !MeetupPolicy::remove_from_mine(&user, &meetup) {
        return Err(unauthorized());
    }
    meetup.remove_member(user.id).await?;

    Ok(Json(json!({ "data": resource(meetup).await? })))
}

/// A retired slug resolves to its meetup without a redirect, which would turn the POST into a GET.
async fn find_by_slug(slug: &str) -> laravel::Result<Meetup> {
    Meetup::find_by_slug(slug)
        .await?
        .map(|(meetup, _)| meetup)
        .ok_or_else(|| crate::http::model_not_found("Meetup", slug))
}

/// `MeetupResource::make($meetup)`, its logo read lazily.
async fn resource(mut meetup: Meetup) -> laravel::Result<MeetupResource> {
    meetup.load(Meetup::logo).await?;
    MeetupResource::new(&meetup).await
}
