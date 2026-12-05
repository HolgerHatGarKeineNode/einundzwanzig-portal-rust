//! The MCP endpoint of laravel/mcp's `Mcp::web('/mcp', …)`: JSON-RPC over `POST`; `GET` (a server
//! stream) and `DELETE` (ending a session) are not offered.

use laravel::prelude::*;

use crate::http::middleware::RawBody;
use crate::mcp::Reply;
use crate::models::User;

/// `HttpTransport::run`: one JSON reply with the status of its error code, `202` for a
/// notification, or server-sent events for a method that yields several messages.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let body = request
        .extension::<RawBody>()
        .map(|body| body.0.clone())
        .unwrap_or_default();

    let (body, status) = match crate::mcp::handle(&body, &user).await? {
        Reply::Accepted => (String::new(), 202),
        Reply::Json { body, status } => (body, status),
        Reply::Stream(messages) => {
            let events: String = messages.iter().map(|message| format!("data: {message}\n\n")).collect();
            return Ok(Response::new(events)
                .with_header("content-type", "text/event-stream")
                .with_header("x-accel-buffering", "no"));
        }
    };

    Ok(Response::new(body)
        .with_status(status)
        .with_header("content-type", "application/json"))
}

/// `response('', 405)->header('Allow', 'POST')`, with the content type Symfony gives a response
/// without one.
pub async fn method_not_allowed() -> Response {
    Response::new(String::new())
        .with_status(405)
        .with_header("allow", "POST")
        .with_header("content-type", "text/html; charset=utf-8")
}
