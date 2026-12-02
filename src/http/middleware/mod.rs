mod browser_errors;
mod guests;
mod handle_inertia_requests;
mod locale;
mod verein_gate;

use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use browser_errors::html_errors_for_browsers;
pub use guests::redirect_guests;
pub use handle_inertia_requests::HandleInertiaRequests;
pub use locale::{localize, set_api_locale, set_timezone};
pub use verein_gate::verein_gate_token;

/// Symfony's default for responses without a `Cache-Control` header, which every response of the
/// PHP API carries. `CacheHeaders` writes `private, no-cache` and only on successful `GET`s.
#[middleware]
pub async fn default_cache_control(request: Request, next: Next) -> Response {
    let response = next.run(request).await;

    // Symfony's `RedirectResponse` drops the default from a permanent redirect.
    if response.headers().contains_key("cache-control") || response.status() == StatusCode::MOVED_PERMANENTLY {
        response
    } else {
        response.with_header("cache-control", "no-cache, private")
    }
}

/// Symfony routes the decoded path, so a `%2F` in the country segment splits it in two and no
/// route of the PHP app matches; the router here keeps it inside the parameter.
#[middleware]
pub async fn reject_slashed_country(request: Request, next: Next) -> laravel::Result<Response> {
    if request.route("country").is_some_and(|country| country.contains('/')) {
        return Err(laravel::abort_with(404, ""));
    }

    Ok(next.run(request).await)
}

/// The PHP app's `calendar` limiter: 60 feed downloads a minute per IP address, signed in or not.
#[middleware]
pub async fn throttle_calendar(request: Request, next: Next) -> laravel::Result<Response> {
    let ip = request.ip().to_string();

    Throttle::per_minute(60)
        .bucket("calendar")
        .by(ip)
        .handle(request, next)
        .await
}
