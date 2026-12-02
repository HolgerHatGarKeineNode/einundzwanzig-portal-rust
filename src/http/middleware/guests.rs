use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::http::redirect_page::RedirectPage;
use crate::models::User;

/// The PHP app's `auth` middleware on pages: a guest goes to `/login`, or gets `401` when the
/// request expects JSON. `Authenticate` answers `401` to everyone until a handler is marked
/// `#[laravel::auth::page(login)]`, which the login page port brings.
#[middleware]
pub async fn redirect_guests(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(next.run(request).await);
    }

    if request.expects_json() {
        return Err(laravel::abort_with(401, "Unauthenticated."));
    }

    Ok(RedirectPage::to(crate::http::url::to("login")).into_response())
}
