//! `settings.api-tokens`: personal Sanctum tokens for the course API.

use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Serialize;

use super::{SettingsNav, settings_url};
use crate::http::pages::{LocalMoment, Seo, Visit, seo};
use crate::models::{PersonalAccessToken, User};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiTokens {
    seo: Seo,
    nav: SettingsNav,
    tokens: Vec<TokenRow>,
    store_url: String,
    /// The server's clock, for "Zuletzt verwendet" as a relative time.
    now: LocalMoment,
}

#[derive(Serialize)]
struct TokenRow {
    id: i64,
    name: String,
    last_used_at: Option<LocalMoment>,
    created_at: Option<LocalMoment>,
    destroy_url: String,
}

/// The user's tokens, newest first (`tokens()->latest()`).
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let tokens = PersonalAccessToken::of(&user)
        .order_by(PersonalAccessToken::created_at.desc())
        .get()
        .await?;
    let store_url = settings_url(&visit, "api-tokens");

    Ok(inertia::render(
        "Settings/ApiTokens",
        ApiTokens {
            seo: Seo::new(&visit, seo::SETTINGS_API_TOKENS).await?,
            nav: SettingsNav::of(&visit),
            tokens: tokens
                .into_iter()
                .map(|token| TokenRow {
                    destroy_url: format!("{store_url}/{}", token.id),
                    id: token.id,
                    name: token.name,
                    last_used_at: token.last_used_at.map(LocalMoment::of),
                    created_at: token.created_at.map(LocalMoment::of),
                })
                .collect(),
            store_url,
            now: LocalMoment::of(laravel::now().timestamp()),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateToken {
    #[validate(required, max_length(255))]
    name: String,
}

/// `createToken`: the plain text is flashed once and never stored.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<CreateToken>,
) -> laravel::Result<Redirect> {
    let token = PersonalAccessToken::issue(&user, &form.name).await?;
    inertia::flash("plainTextToken", token)?;

    Ok(Redirect::back())
}

/// `deleteToken`: only among the user's own tokens; any other id deletes nothing.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((_country, token)): Params<(String, i64)>,
) -> laravel::Result<Redirect> {
    PersonalAccessToken::of(&user)
        .filter(PersonalAccessToken::id.eq(token))
        .delete()
        .await?;

    Ok(Redirect::back())
}
