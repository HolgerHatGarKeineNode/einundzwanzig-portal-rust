//! The PHP app's MCP server, `EinundzwanzigServer` on laravel/mcp 1.2.1: JSON-RPC 2.0 over one
//! HTTP endpoint, answered message by message as `Laravel\Mcp\Server::handle` does, with its error
//! codes and messages. The tool definitions are the PHP app's `tools/list` output, kept verbatim in
//! `tools.json`, because clients cache and compare them.

pub mod headers;
mod protocol;
pub mod records;
mod tools;

use serde_json::{Map, Value, json};

use crate::models::User;

pub use protocol::Reply;

/// `#[Name]`, `#[Version]` and `#[Instructions]` of `EinundzwanzigServer`.
const SERVER_NAME: &str = "EINUNDZWANZIG API";
const SERVER_VERSION: &str = "1.0.0";
const INSTRUCTIONS: &str = include_str!("instructions.txt");

/// `ProtocolVersion::initializeSupported()`: what `initialize` agrees to, newest first. Any other
/// requested version gets the first.
pub const INITIALIZE_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

/// `ProtocolVersion::serverSupported()`: the one version a request may name in its `_meta`.
const SERVER_PROTOCOL_VERSIONS: [&str; 1] = ["2026-07-28"];

/// `$maxPaginationLength` and `$defaultPaginationLength` of `EinundzwanzigServer`.
const PAGE_LENGTH: i64 = 1000;

/// One HTTP request body as the server handles it.
pub async fn handle(body: &[u8], user: &User) -> laravel::Result<Reply> {
    protocol::handle(body, user).await
}

/// `Initialize::handle`, only for a legacy request.
fn initialize(params: &Map<String, Value>) -> Value {
    let version = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .filter(|requested| INITIALIZE_VERSIONS.contains(requested))
        .unwrap_or(INITIALIZE_VERSIONS[0]);

    json!({
        "protocolVersion": version,
        "capabilities": capabilities(),
        "serverInfo": implementation(),
        "instructions": INSTRUCTIONS,
    })
}

/// `Discover::handle` (`server/discover`).
fn discover() -> Value {
    json!({
        "supportedVersions": SERVER_PROTOCOL_VERSIONS,
        "capabilities": capabilities(),
        "instructions": INSTRUCTIONS,
    })
}

/// `Server::$capabilities`: no extensions, because the server has no app resources.
fn capabilities() -> Value {
    json!({
        "tools": { "listChanged": false },
        "resources": { "listChanged": false },
        "prompts": { "listChanged": false },
    })
}

/// `Implementation::toArray()` of the server: no title, description, icons or website.
fn implementation() -> Value {
    json!({ "name": SERVER_NAME, "version": SERVER_VERSION })
}
