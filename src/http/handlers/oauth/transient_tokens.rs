//! Passport's `TransientTokenController`.

use laravel::auth::Auth;
use laravel::prelude::*;

use crate::models::User;
use crate::oauth::transient;

/// `POST /oauth/token/refresh`: a fresh `laravel_token` cookie for the signed-in user.
pub async fn store(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let user = auth
        .user()
        .await?
        .ok_or_else(|| laravel::Error::msg("the user signed out during the token refresh"))?;
    let cookie = transient::cookie(user.id, &request.session()?.token(), request.encrypter()?.key())?;

    Ok(Response::new("Refreshed.")
        .with_header("content-type", "text/html; charset=UTF-8")
        .with_cookie(cookie))
}
