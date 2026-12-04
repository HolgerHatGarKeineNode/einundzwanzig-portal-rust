use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;

use crate::config::services::SanctumConfig;
use crate::models::{PersonalAccessToken, Tokenable, User};

/// Laravel Sanctum's bearer guard (v4) over the PHP app's `personal_access_tokens`, so tokens
/// issued there keep working here. The framework ships no token package, only the custom
/// `RequestGuard` this implements (authentication.md, "Stateless authentication").
#[singleton]
pub struct SanctumTokens;

impl RequestGuard for SanctumTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        Ok(self.authenticate(request).await?.map(|(user, _)| user))
    }
}

impl SanctumTokens {
    /// The user and the token that authenticated them, recording the token's use.
    pub async fn authenticate(&self, request: &Request) -> laravel::Result<Option<(User, PersonalAccessToken)>> {
        let Some(bearer) = bearer_token(request).filter(|bearer| is_well_formed(bearer)) else {
            return Ok(None);
        };

        let Some(mut token) = PersonalAccessToken::find_by_bearer(bearer).await? else {
            return Ok(None);
        };

        if token.is_expired(laravel::config().section::<SanctumConfig>().expiration) {
            return Ok(None);
        }

        let Tokenable::User(user) = (*token.tokenable).clone();
        update!(token {
            last_used_at: crate::php::date::stored_now()?
        })
        .await?;

        Ok(Some((user, token)))
    }
}

/// Laravel's `Request::bearerToken`: whatever follows the last `Bearer ` (any case) up to the first
/// comma, untrimmed. The framework's `bearer_token()` (laravel-rust-http 0.1.3) only reads a
/// leading `Bearer` word and trims the rest, which accepts and rejects different headers.
pub(crate) fn bearer_token(request: &Request) -> Option<&str> {
    let header = request.header("authorization")?;
    let position = header.to_ascii_lowercase().rfind("bearer ")?;
    let token = &header[position + "bearer ".len()..];

    Some(token.split_once(',').map_or(token, |(token, _)| token))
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
