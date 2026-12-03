use laravel::prelude::*;
use serde::Serialize;

use crate::http::requests::input;
use crate::models::{Meetup, User};
use crate::php::validate::{Rule, Validator};

/// The token holder's profile, shaped exactly as the PHP app's `GET /api/user`.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    Ok(Json(Profile::of(user).await?)
        .into_response()
        .with_header("cache-control", "no-store, private"))
}

/// `UserController::update`: the token holder renames themselves; nothing else is writable here.
pub async fn update(Authenticated(mut user): Authenticated<User>, request: Request) -> laravel::Result<Json<Profile>> {
    let input = input(&request);
    let mut validator = Validator::new(&input);
    validator
        .check("name", &[Rule::Required, Rule::String, Rule::Max(255)])
        .await?;
    validator.finish()?;

    user.rename(input["name"].as_str().unwrap_or_default()).await?;

    Ok(Json(Profile::of(User::find_or_fail(user.id).await?).await?))
}

#[derive(Serialize)]
pub struct Profile {
    id: i64,
    name: String,
    email: Option<String>,
    nostr: Option<String>,
    is_lecturer: bool,
    is_leader: bool,
    avatar: String,
}

impl Profile {
    /// `profilePayload`: the leader flag is "leads any meetup".
    async fn of(user: User) -> laravel::Result<Self> {
        Ok(Self {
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
        })
    }
}
