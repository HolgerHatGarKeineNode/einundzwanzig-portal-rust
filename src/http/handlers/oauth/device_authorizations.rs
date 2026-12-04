//! The user's half of Passport's device authorization grant. The PHP app registers its routes but
//! binds no `deviceUserCodeView` or `deviceAuthorizationView`, so both pages fail with `500` there
//! and no device code is ever put in a session to approve or deny. The routes answer the same.

use laravel::prelude::*;
use serde_json::Value;

use super::authorizations::{AuthTokenQuery, pull_from_session};

const DEVICE_CODE: &str = "deviceCode";

/// `GET /oauth/device` and `GET /oauth/device/authorize`.
pub async fn show() -> laravel::Result<Response> {
    Err(laravel::Error::msg(
        "Passport's device authorization views are not bound, as in the PHP app",
    ))
}

/// `POST /oauth/device/authorize`.
pub async fn store(Query(query): Query<AuthTokenQuery>, request: Request) -> laravel::Result<Response> {
    answer(query, &request)
}

/// `DELETE /oauth/device/authorize`.
pub async fn destroy(Query(query): Query<AuthTokenQuery>, request: Request) -> laravel::Result<Response> {
    answer(query, &request)
}

/// A matching `auth_token` leads to the device code in the session, which nothing ever puts there.
fn answer(query: AuthTokenQuery, request: &Request) -> laravel::Result<Response> {
    pull_from_session::<Value>(query, request, DEVICE_CODE)?;

    Err(laravel::Error::msg("Device code was not present in the session."))
}
