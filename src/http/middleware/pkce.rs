use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::php::validate::filled;

#[laravel::query]
pub struct PkceQuery {
    code_challenge: Option<Value>,
    code_challenge_method: Option<Value>,
}

/// The PHP app's `EnforcePkceS256` on `oauth/authorize`: a code challenge must use `S256`, since
/// `plain` would hand the verifier to anyone who sees the authorization request.
#[middleware]
pub async fn enforce_pkce_s256(request: Request, next: Next) -> laravel::Result<Response> {
    let mut request = request;
    request.load_input().await?;
    let query: PkceQuery = request.query().await?;
    let body: Map<String, Value> = request.parse().unwrap_or_default();
    // `$request->input()`: the body over the query string.
    let challenge = body.get("code_challenge").cloned().or(query.code_challenge);
    let method = match body.contains_key("code_challenge_method") {
        true => body.get("code_challenge_method").cloned(),
        false => query.code_challenge_method.or(Some(Value::from("plain"))),
    };
    if filled(challenge.as_ref()) && method.as_ref().and_then(Value::as_str) != Some("S256") {
        return Err(laravel::abort_with(
            400,
            "Es wird ausschließlich die PKCE-Methode \"S256\" unterstützt.",
        ));
    }

    Ok(next.run(request).await)
}
