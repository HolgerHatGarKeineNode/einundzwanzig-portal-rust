//! Laravel Passport's routes and laravel/mcp's OAuth discovery and client registration.

pub mod authorization_server_metadata;
pub mod authorizations;
pub mod clients;
pub mod device_authorizations;
pub mod device_codes;
pub mod protected_resource_metadata;
pub mod tokens;
pub mod transient_tokens;

use laravel::axum::body::Body;
use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::http::middleware::RawBody;

/// The body's own input, without the query string, as league reads `getParsedBody()`: a JSON or
/// form body cleaned by `TrimStrings` and `ConvertEmptyStringsToNull`. A body that does not parse
/// counts as empty, as it leaves PHP's request input empty.
pub async fn body_input(request: &Request) -> Map<String, Value> {
    let bytes = request
        .extension::<RawBody>()
        .map(|body| body.0.clone())
        .unwrap_or_default();
    let mut builder = laravel::axum::http::Request::builder().method("POST").uri("/");
    if let Some(content_type) = request.header("content-type") {
        builder = builder.header("content-type", content_type);
    }
    let Ok(http) = builder.body(Body::from(bytes)) else {
        return Map::new();
    };
    let mut body = Request::from_http(http);
    if body.load_input().await.is_err() {
        return Map::new();
    }
    let mut input = Value::Object(body.parse::<Map<String, Value>>().unwrap_or_default());
    crate::php::validate::clean(&mut input);

    match input {
        Value::Object(input) => input,
        _ => Map::new(),
    }
}

/// `$request->header('Authorization')`.
pub fn authorization(request: &Request) -> Option<String> {
    request.header("authorization").map(str::to_owned)
}

/// A JSON response as `response()->json()` writes it: slashes and non-ASCII escaped.
pub fn json(status: u16, body: &Value) -> Response {
    Response::new(crate::php::json::encode_escaped(body))
        .with_status(status)
        .with_header("content-type", "application/json")
}
