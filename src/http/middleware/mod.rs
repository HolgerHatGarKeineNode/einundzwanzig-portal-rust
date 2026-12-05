mod body;
mod browser_errors;
mod guests;
mod handle_inertia_requests;
mod locale;
mod mcp;
mod pkce;
mod verein_gate;

use laravel::http::middleware::Throttle;
use laravel::http::{HeaderValue, Method, Next, middleware};
use laravel::prelude::*;

use crate::http::handlers::error_pages;
use crate::http::pages::country_is;
use crate::models::Country;

pub use body::{RawBody, raw_body};
pub use browser_errors::{JsonErrorResponse, html_errors_for_browsers};
pub use guests::{redirect_authenticated, redirect_guests, to_login};
pub use handle_inertia_requests::HandleInertiaRequests;
pub use locale::{localize, set_api_locale, set_timezone};
pub use mcp::{mcp_origin, mcp_transport};
pub use pkce::enforce_pkce_s256;
pub use verein_gate::verein_gate_token;

/// The PHP app's fallback route takes only `GET` and `HEAD`, so Laravel's router answers any other
/// method on an unmatched path before the web group runs: a `405` naming both verbs, and for
/// `OPTIONS` a `200` that lists them. The framework's fallback takes every method, hence this
/// middleware, outside the session and the CSRF check.
#[middleware]
pub async fn fallback_methods(request: Request, next: Next) -> laravel::Result<Response> {
    let method = request.method().clone();
    // `route_is` never matches a fallback, whose handler the router keeps apart; its name still does.
    let fallback = request
        .current_route()
        .is_some_and(|route| route.handler() == std::any::type_name_of_val(&error_pages::fallback));
    if !fallback || method == Method::GET || method == Method::HEAD {
        return Ok(next.run(request).await);
    }
    if method == Method::OPTIONS {
        return Ok(Response::new(String::new())
            .with_header("allow", "GET,HEAD")
            .with_header("content-type", "text/html; charset=utf-8"));
    }

    // `Request::path()`: the raw path without its outer slashes, `/` for the root.
    let path = match request.uri().path().trim_matches('/') {
        "" => "/",
        path => path,
    };
    Err(laravel::abort_with(
        405,
        format!("The {method} method is not supported for route {path}. Supported methods: GET, HEAD."),
    )
    .with_header("allow", "GET, HEAD"))
}

/// OLD's web server answers a file below `public/` before PHP runs, so `public/img/*` wins over
/// the `img/{path}` Glide route and carries no session or security headers. The framework routes
/// first and serves `public/` only when nothing matched; `/img/` is the one prefix a route shadows,
/// so only there a file is answered ahead of the router.
#[middleware]
pub async fn public_images_first(request: Request, next: Next) -> laravel::Result<Response> {
    let is_read = request.method() == Method::GET || request.method() == Method::HEAD;
    let file = request
        .uri()
        .path()
        .strip_prefix("/img/")
        .filter(|path| is_read && crate::http::handlers::images::routable(path))
        .map(|path| laravel::config().app.public_path(format!("img/{path}")))
        .filter(|file| file.is_file());

    Ok(match file {
        Some(file) => laravel::http::File::new(file).into_response(),
        None => next.run(request).await,
    })
}

/// The paths of `passport.authorizations.*`, `passport.device` and
/// `passport.device.authorizations.*`; `passport.token.refresh` is not one of them.
const CONSENT_PATHS: [&str; 3] = ["/oauth/authorize", "/oauth/device", "/oauth/device/authorize"];

/// laravel/mcp's `AddAuthorizationFramingHeaders` (v1.2.1): the OAuth consent pages may not be
/// framed, or another site could trick a user into approving a client. The PHP app pushes it as
/// global middleware matched by route name, so it wraps every answer of those routes, a 419 from
/// the CSRF check too; hence the outermost web middleware, matched by the routes' paths. The
/// framing header replaces `SecurityHeaders`' `SAMEORIGIN`; the policy is appended.
#[middleware]
pub async fn deny_framing(request: Request, next: Next) -> Response {
    let path = request.uri().path().trim_end_matches('/');
    let consent = CONSENT_PATHS.contains(&path);
    let mut response = next.run(request).await;
    if !consent {
        return response;
    }
    let headers = response.headers_mut();
    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
    headers.append(
        "content-security-policy",
        HeaderValue::from_static("frame-ancestors 'none'"),
    );

    response
}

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
