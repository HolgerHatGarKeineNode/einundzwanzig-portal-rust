use laravel::http::{Next, middleware};
use laravel::prelude::*;
use subtle::ConstantTimeEq;

use crate::config::services::VereinGateConfig;

/// The PHP app's `VereinGateToken`: the Bearer token must equal `VEREIN_GATE_TOKEN`, compared in
/// constant time; an unset token closes the route.
#[middleware]
pub async fn verein_gate_token(request: Request, next: Next) -> laravel::Result<Response> {
    let config = laravel::config();
    let expected = config
        .section::<VereinGateConfig>()
        .token
        .as_deref()
        .unwrap_or_default();
    let provided = crate::http::guards::bearer_token(&request).unwrap_or_default();

    if expected.is_empty() || !bool::from(expected.as_bytes().ct_eq(provided.as_bytes())) {
        return Err(laravel::abort_with(401, "Ungültiges oder fehlendes Bearer-Token."));
    }

    Ok(next.run(request).await)
}
