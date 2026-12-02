use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Meetup, User};

/// The token holder's profile, shaped exactly as the PHP app's `GET /api/user`.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    let profile = Profile {
        id: user.id,
        email: user.email_address().await?,
        is_leader: Meetup::query()
            .has_where(Meetup::leaders, User::id.eq(user.id))
            .exists()
            .await?,
        avatar: user.profile_photo_url().await?,
        name: user.name,
        nostr: user.nostr,
        is_lecturer: user.is_lecturer,
    };

    Ok(Json(profile)
        .into_response()
        .with_header("cache-control", "no-store, private"))
}

#[derive(Serialize)]
struct Profile {
    id: i64,
    name: String,
    email: Option<String>,
    nostr: Option<String>,
    is_lecturer: bool,
    is_leader: bool,
    avatar: String,
}
