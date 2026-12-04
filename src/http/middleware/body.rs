use laravel::axum::body::{Bytes, to_bytes};
use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// The request body as sent, read before the framework parses it as input. The MCP endpoint
/// answers a JSON body that does not parse with a JSON-RPC parse error and the token endpoint
/// with `unsupported_grant_type`, not with the framework's `400`.
#[derive(Clone)]
pub struct RawBody(pub Bytes);

/// The largest body read, the framework's default `LimitBody`.
const MAX_BODY: usize = 2 * 1024 * 1024;

#[middleware]
pub async fn raw_body(request: Request, next: Next) -> laravel::Result<Response> {
    let mut http = request.into_http();
    let body = std::mem::take(http.body_mut());
    let bytes = to_bytes(body, MAX_BODY)
        .await
        .map_err(|error| laravel::Error::new(StatusCode::PAYLOAD_TOO_LARGE, error))?;
    http.extensions_mut().insert(RawBody(bytes));

    Ok(next.run(Request::from_http(http)).await)
}
