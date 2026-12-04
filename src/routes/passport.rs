//! Laravel Passport's `routes/web.php` under `/oauth`, with the grants the PHP app enables.

use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::oauth::{authorizations, device_authorizations, device_codes, tokens, transient_tokens};
use crate::http::middleware::{default_cache_control, enforce_pkce_s256, raw_body, redirect_guests};

/// The token endpoints, outside every middleware group but with Symfony's default `Cache-Control`
/// on what does not set its own; `throttle` allows 60 requests a minute.
pub fn routes(route: &mut Router) {
    route.middleware(default_cache_control).group(|route| {
        route
            .post("/oauth/token", tokens::store)
            .middleware((raw_body, Throttle::per_minute(60)));
        route
            .post("/oauth/device/code", device_codes::store)
            .middleware((raw_body, Throttle::per_minute(60)));
    });
}

/// The browser's pages, in the `web` group.
pub fn web(route: &mut Router) {
    route
        .get("/oauth/authorize", authorizations::show)
        .middleware(enforce_pkce_s256);
    route.get("/oauth/device", device_authorizations::show);

    route.middleware((enforce_pkce_s256, redirect_guests)).group(|route| {
        route.post("/oauth/authorize", authorizations::store);
        route.delete("/oauth/authorize", authorizations::destroy);
    });
    route.middleware(redirect_guests).group(|route| {
        route.get("/oauth/device/authorize", device_authorizations::show);
        route.post("/oauth/device/authorize", device_authorizations::store);
        route.delete("/oauth/device/authorize", device_authorizations::destroy);
        route.post("/oauth/token/refresh", transient_tokens::store);
    });
}
