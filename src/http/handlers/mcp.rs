//! The MCP endpoint of laravel/mcp's `Mcp::web('/mcp', …)`: JSON-RPC over `POST`; `GET` (a server
//! stream) and `DELETE` (ending a session) are not offered.

use laravel::prelude::*;

use crate::http::middleware::RawBody;
use crate::models::User;

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let body = request
        .extension::<RawBody>()
        .map(|body| body.0.clone())
        .unwrap_or_default();
    let reply = crate::mcp::handle(&body, &user).await?;

    let response = match reply.body {
        Some(body) => Response::new(body),
        None => Response::new(String::new()).with_status(202),
    }
    .with_header("content-type", "application/json");

    Ok(match reply.session_id {
        Some(session_id) => response.with_header("mcp-session-id", session_id),
        None => response,
    })
}

/// `response('', 405)->header('Allow', 'POST')`, with the content type Symfony gives a response
/// without one.
pub async fn method_not_allowed() -> Response {
    Response::new(String::new())
        .with_status(405)
        .with_header("allow", "POST")
        .with_header("content-type", "text/html; charset=utf-8")
}
