use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::http::handlers::auth::INTENDED;
use crate::http::redirect_page::{RedirectPage, stays_on_site};
use crate::models::User;

/// The PHP app's `auth` middleware on pages: a guest goes to `/login`, or gets `401` when the
/// request expects JSON. `redirect()->guest()` remembers the page for after the login: a `GET`
/// page itself, otherwise the page the request came from. Unlike the PHP app, a referer on
/// another site is not remembered. The native `Authenticate` answers with a bare redirect, not
/// the PHP app's Symfony page.
#[middleware]
pub async fn redirect_guests(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(next.run(request).await);
    }

    to_login(&request)
}

/// `redirect()->guest(route('login'))` for an unauthenticated request, or `401` when it expects
/// JSON.
pub fn to_login(request: &Request) -> laravel::Result<Response> {
    if request.expects_json() {
        return Err(laravel::abort_with(401, "Unauthenticated."));
    }

    let intended = if request.method() == laravel::http::Method::GET {
        Some(request.full_url())
    } else {
        request
            .header("referer")
            .filter(|referer| stays_on_site(referer))
            .map(str::to_owned)
    };
    if let Some(intended) = intended {
        request.session()?.put(INTENDED, intended);
    }

    Ok(RedirectPage::to(crate::http::url::to("login")).into_response())
}

/// The PHP app's `guest` middleware: a signed-in user is sent to the dashboard.
#[middleware]
pub async fn redirect_authenticated(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(RedirectPage::to(crate::http::url::to("dashboard")).into_response());
    }

    Ok(next.run(request).await)
}
