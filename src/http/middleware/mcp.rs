use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// laravel/mcp's `ReorderJsonAccept` and `AddWwwAuthenticateHeader` around `/mcp`: an `Accept`
/// list gets its JSON types first, so errors come back as JSON, and a `401` points the client at
/// the protected resource metadata, where its OAuth flow starts.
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
