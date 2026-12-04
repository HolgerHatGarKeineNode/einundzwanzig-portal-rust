use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::prelude::*;

use super::{PassportTokens, SanctumTokens};
use crate::models::User;

/// The scope (Passport) or ability (Sanctum) a token needs on the MCP endpoint.
pub const MCP_SCOPE: &str = "mcp:use";

/// The PHP app's `auth:sanctum,api` plus `EnsureMcpScope` on `/mcp`: a Sanctum token first, then a
/// Passport access token (or, without a bearer token, Passport's `laravel_token` cookie), and a
/// token without `mcp:use` (or `*`) is refused with `403` instead of
/// `401`, before the throttle counts the request.
#[singleton]
pub struct McpTokens;

impl RequestGuard for McpTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let granted = match laravel::resolve::<SanctumTokens>().await?.authenticate(request).await? {
            Some((user, token)) => Some((user, token.can(MCP_SCOPE))),
            None => match request.bearer_token() {
                Some(bearer) => laravel::resolve::<PassportTokens>()
                    .await?
                    .authenticate(bearer)
                    .await?
                    .ok()
                    .map(|(user, token)| (user, token.can(MCP_SCOPE))),
                // Passport's `TransientToken` of the cookie can every scope.
                None => crate::oauth::transient::user(request).await?.map(|user| (user, true)),
            },
        };

        match granted {
            Some((_, false)) => Err(laravel::abort_with(
                403,
                "Das Token besitzt nicht den erforderlichen Scope \"mcp:use\".",
            )),
            Some((user, true)) => Ok(Some(user)),
            None => Ok(None),
        }
    }
}
