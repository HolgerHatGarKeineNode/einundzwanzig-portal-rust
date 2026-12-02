use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{PersonalAccessToken, Tokenable, User};

/// Laravel Sanctum's bearer guard (v4) over the PHP app's `personal_access_tokens`, so tokens
/// issued there keep working here. The framework ships no token package, only the custom
/// `RequestGuard` this implements (authentication.md, "Stateless authentication").
#[singleton]
pub struct SanctumTokens;

impl RequestGuard for SanctumTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(bearer) = request.bearer_token().filter(|bearer| is_well_formed(bearer)) else {
            return Ok(None);
        };

        let Some(mut token) = PersonalAccessToken::find_by_bearer(bearer).await? else {
            return Ok(None);
        };

        if token.is_expired() {
            return Ok(None);
        }

        let Tokenable::User(user) = (*token.tokenable).clone();
        update!(token {
            last_used_at: laravel::now()
        })
        .await?;

        Ok(Some(user))
    }
}

/// Sanctum's `isValidBearerToken`, including PHP's `empty()`, which also rejects `"0"`.
fn is_well_formed(bearer: &str) -> bool {
    let secret = match bearer.split_once('|') {
        Some((id, secret)) if !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()) => secret,
        Some(_) => return false,
        None => bearer,
    };

    !secret.is_empty() && secret != "0"
}
