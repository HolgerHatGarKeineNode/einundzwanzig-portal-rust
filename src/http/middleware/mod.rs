mod body;
mod browser_errors;
mod guests;
mod handle_inertia_requests;
mod locale;
mod mcp;
mod pkce;
mod verein_gate;

use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::http::pages::country_is;
use crate::models::Country;

pub use body::{RawBody, raw_body};
pub use browser_errors::{JsonErrorResponse, html_errors_for_browsers};
pub use guests::{redirect_authenticated, redirect_guests, to_login};
pub use handle_inertia_requests::HandleInertiaRequests;
pub use locale::{localize, set_api_locale, set_timezone};
pub use mcp::mcp_transport;
pub use pkce::enforce_pkce_s256;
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

/// `redirect()->back()` with neither a `Referer` nor a previous page in the session goes to
/// `url('/')`: the request's host under the forced `https` of production, without a trailing slash.
/// `Redirect::back` (and the validation redirect built on it) sends `{origin}/` there instead, so
/// that one fallback target becomes `url::to("/")` here, whichever handler sent it.
#[middleware]
pub async fn php_back_fallback(request: Request, next: Next) -> Response {
    let has_previous = request.header("referer").is_some()
        || request
            .session()
            .ok()
            .and_then(|session| session.previous_url())
            .is_some();
    let fallback = (!has_previous).then(|| format!("{}/", request.origin()));

    let response = next.run(request).await;
    let went_to_fallback = fallback.is_some_and(|fallback| {
        response
            .headers()
            .get("location")
            .is_some_and(|location| location == fallback.as_str())
    });
    if went_to_fallback {
        response.with_header("location", crate::http::url::to("/").trim_end_matches('/'))
    } else {
        response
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

/// The PHP app's `country` route binder: a segment that no country's code matches, in any case, is
/// not found. Middleware runs in the order given, a group's before the route's own, so it is listed
/// after `redirect_guests` and the throttles where the PHP route has `auth` or `throttle`, which
/// `SubstituteBindings` sorts after; a route without them in the PHP app lists it first.
#[middleware]
pub async fn known_country(request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(country) = request.route("country")
        && !Country::query().filter(country_is(country)).exists().await?
    {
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
