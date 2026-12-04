use laravel::prelude::*;

use super::{authorization, body_input};

/// `POST /oauth/device/code`: Passport's `DeviceCodeController`, a new device code for a client
/// that may use the device code grant.
pub async fn store(request: Request) -> laravel::Result<Response> {
    let body = body_input(&request).await;

    crate::oauth::device::issue_code(&body, authorization(&request).as_deref()).await
}
