mod handle_inertia_requests;
mod locale;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;
pub use locale::{localize, set_api_locale, set_timezone};

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

/// Symfony's default for responses without a `Cache-Control` header, which every response of the
/// PHP API carries. `CacheHeaders` writes `private, no-cache` and only on successful `GET`s.
#[middleware]
pub async fn default_cache_control(request: Request, next: Next) -> Response {
    let response = next.run(request).await;

    if response.headers().contains_key("cache-control") {
        response
    } else {
        response.with_header("cache-control", "no-cache, private")
    }
}
