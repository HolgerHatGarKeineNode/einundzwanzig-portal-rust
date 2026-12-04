//! The PHP app's MCP server, `EinundzwanzigServer` on laravel/mcp 0.9.5: JSON-RPC 2.0 over one
//! HTTP endpoint, answered message by message as `Laravel\Mcp\Server::handle` does, with its error
//! codes and messages. The tool definitions are the PHP app's `tools/list` output, kept verbatim in
//! `tools.json`, because clients cache and compare them.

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

/// `ProtocolVersion::supported()`, newest first; `initialize` without a version gets the first.
const PROTOCOL_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// `$maxPaginationLength` and `$defaultPaginationLength` of `EinundzwanzigServer`.
const PAGE_LENGTH: i64 = 1000;

/// One HTTP request body as the server handles it: the reply, or none for a notification.
pub async fn handle(body: &[u8], user: &User) -> laravel::Result<Reply> {
    protocol::handle(body, user).await
}

/// `Initialize::handle`: a requested version must be one of the supported ones.
fn initialize(params: &Map<String, Value>) -> Result<Value, protocol::Failure> {
    let requested = params.get("protocolVersion").filter(|version| !version.is_null());
    let version = match requested {
        None => PROTOCOL_VERSIONS[0],
        Some(Value::String(version)) if PROTOCOL_VERSIONS.contains(&version.as_str()) => version.as_str(),
        Some(requested) => {
            return Err(protocol::Failure::new(-32602, "Unsupported protocol version")
                .with_data(json!({ "supported": PROTOCOL_VERSIONS, "requested": requested })));
        }
    };

    Ok(json!({
        "protocolVersion": version,
        "capabilities": {
            "tools": { "listChanged": false },
            "resources": { "listChanged": false },
            "prompts": { "listChanged": false },
        },
        "serverInfo": { "name": SERVER_NAME, "version": SERVER_VERSION },
        "instructions": INSTRUCTIONS,
    }))
}
