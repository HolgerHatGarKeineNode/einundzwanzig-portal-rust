//! The PHP app's `routes/ai.php`: the MCP server and the OAuth discovery and client registration
//! its web clients start from.

use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::guards::McpTokens;
use crate::http::handlers::mcp;
use crate::http::handlers::oauth::{authorization_server_metadata, clients, protected_resource_metadata};
use crate::http::middleware::{default_cache_control, mcp_origin, mcp_transport, raw_body};

/// Outside the `web` and `api` groups, but every response still gets Symfony's default
/// `Cache-Control`, as the PHP app's do.
pub fn routes(route: &mut Router) {
    route.middleware(default_cache_control).group(|route| {
        route.middleware(Throttle::per_minute(30)).group(|route| {
            route.get(
                "/.well-known/oauth-protected-resource",
                protected_resource_metadata::show,
            );
            route.get(
                "/.well-known/oauth-authorization-server",
                authorization_server_metadata::show,
            );
            route.get(
                "/.well-known/oauth-protected-resource/{*path}",
                protected_resource_metadata::show_nested,
            );
            route.get(
                "/.well-known/oauth-authorization-server/{*path}",
                authorization_server_metadata::show,
            );
            route.post("/oauth/register", clients::store).middleware(raw_body);
        });

        route.get("/mcp", mcp::method_not_allowed).middleware(mcp_origin);
        route.delete("/mcp", mcp::method_not_allowed).middleware(mcp_origin);
        route.post("/mcp", mcp::store).middleware((
            mcp_origin,
            raw_body,
            mcp_transport,
            Authenticate::via::<McpTokens>(),
            Throttle::per_minute(60),
        ));
    });
}
