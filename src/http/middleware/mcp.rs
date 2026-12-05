use laravel::http::{Next, middleware};
use laravel::prelude::*;

use super::RawBody;
use crate::mcp::headers;

/// laravel/mcp's `ValidateOrigin`, first on every `/mcp` route: a browser origin other than a
/// loopback host or the app itself is refused before authentication and throttling.
#[middleware]
pub async fn mcp_origin(request: Request, next: Next) -> laravel::Result<Response> {
    let origin = request.headers().get("origin").map(|origin| origin.as_bytes());
    if headers::origin_allowed(origin, &laravel::config().app.url) {
        return Ok(next.run(request).await);
    }

    Ok(json_response(headers::forbidden_origin(), 403))
}

/// laravel/mcp's `ReorderJsonAccept`, `ValidateMcpHeaders` and `AddWwwAuthenticateHeader` around
/// `/mcp`, in that order: an `Accept` list gets its JSON types first, so errors come back as JSON;
/// the transport headers must agree with the message; and a `401` points the client at the
/// protected resource metadata, where its OAuth flow starts.
#[middleware]
pub async fn mcp_transport(request: Request, next: Next) -> laravel::Result<Response> {
    let mut http = request.into_http();
    if let Some(accept) = http.headers().get("accept").and_then(|accept| accept.to_str().ok())
        && accept.contains(',')
    {
        let mut types: Vec<&str> = accept.split(',').map(crate::php::trim).collect();
        types.sort_by_key(|kind| !kind.contains("application/json"));
        let reordered = types.join(", ");
        http.headers_mut()
            .insert("accept", reordered.parse().map_err(laravel::Error::from)?);
    }

    let body = http
        .extensions()
        .get::<RawBody>()
        .map(|body| body.0.clone())
        .unwrap_or_default();
    let refusal = headers::refusal(&body, |name| http.headers().get(name).map(|value| value.as_bytes()));
    if let Some(refusal) = refusal {
        return Ok(json_response(refusal, 400));
    }

    let request = Request::from_http(http);
    let path = request.uri().path().trim_start_matches('/').to_owned();

    let response = next.run(request).await;
    if response.status() != StatusCode::UNAUTHORIZED {
        return Ok(response);
    }
    let metadata = crate::http::url::to(&format!(".well-known/oauth-protected-resource/{path}"));

    Ok(response.with_header(
        "www-authenticate",
        format!("Bearer realm=\"mcp\", resource_metadata=\"{metadata}\""),
    ))
}

/// `response()->json($data, $status)`.
fn json_response(body: String, status: u16) -> Response {
    Response::new(body)
        .with_status(status)
        .with_header("content-type", "application/json")
}
