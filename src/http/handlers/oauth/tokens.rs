use laravel::prelude::*;

use super::{authorization, body_input};
use crate::oauth::tokens::{TokenRequest, respond};

/// `POST /oauth/token`: Passport's `AccessTokenController@issueToken`.
pub async fn store(request: Request) -> laravel::Result<Response> {
    let body = body_input(&request).await;
    let authorization = authorization(&request);

    respond(&TokenRequest {
        body: &body,
        authorization: authorization.as_deref(),
    })
    .await
}
