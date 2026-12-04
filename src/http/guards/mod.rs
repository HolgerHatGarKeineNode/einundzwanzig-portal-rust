//! Bearer token guards for the token formats the PHP app issues.

mod mcp;
mod passport;
mod sanctum;

pub use mcp::{MCP_SCOPE, McpTokens};
pub use passport::{AccessToken, InvalidPublicKey, PassportTokens, Rejection};
pub use sanctum::SanctumTokens;
pub(crate) use sanctum::bearer_token;
