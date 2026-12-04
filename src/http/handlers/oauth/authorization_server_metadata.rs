use laravel::prelude::*;
use serde_json::json;

use super::json;
use crate::http::url;
use crate::oauth::{REGISTERED_GRANT_TYPES, SCOPES};

/// `GET /.well-known/oauth-authorization-server`, under any nested path too: laravel/mcp's
/// `authorizationServerMetadata`.
pub async fn show() -> Response {
    json(
        200,
        &json!({
            "issuer": url::to("/"),
            "authorization_endpoint": url::to("oauth/authorize"),
            "token_endpoint": url::to("oauth/token"),
            "registration_endpoint": url::to("oauth/register"),
            "response_types_supported": ["code"],
            "code_challenge_methods_supported": ["S256"],
            "scopes_supported": [SCOPES[0].0],
            "grant_types_supported": REGISTERED_GRANT_TYPES,
        }),
    )
}
