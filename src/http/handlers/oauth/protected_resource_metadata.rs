use laravel::prelude::*;
use serde_json::json;

use super::json;
use crate::oauth::SCOPES;

/// `GET /.well-known/oauth-protected-resource`.
pub async fn show() -> Response {
    metadata("")
}

/// `GET /.well-known/oauth-protected-resource/{path}`: the resource the path names.
pub async fn show_nested(Params(path): Params<String>) -> Response {
    metadata(&path)
}

/// laravel/mcp's `protectedResourceMetadata`.
fn metadata(path: &str) -> Response {
    json(
        200,
        &json!({
            "resource": crate::http::url::to(&format!("/{path}")),
            "authorization_servers": [crate::http::url::to("/")],
            "scopes_supported": [SCOPES[0].0],
        }),
    )
}
