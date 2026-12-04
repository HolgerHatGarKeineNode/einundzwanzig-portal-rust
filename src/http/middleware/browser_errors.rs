use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::str;
use laravel::view::Html;

use crate::localization;

/// The PHP app's `components.layouts.error` as it renders for an `HttpException`, whose code is
/// never one that shows the message.
const ERROR_PAGE: &str = include_str!("error_page.html");

/// Marks an error response that a handler built as JSON on purpose, as the PHP app's
/// `HttpResponseException` does, so it stays JSON for a browser too.
#[derive(Clone, Copy)]
pub struct JsonErrorResponse;

/// The PHP app renders an API error as an HTML page when the client didn't ask for JSON
/// (`Request::expectsJson()`); the framework always answers the `api` group with JSON.
#[middleware]
pub async fn html_errors_for_browsers(request: Request, next: Next) -> Response {
    let accepts_anything = request
        .acceptable_types()
        .first()
        .is_none_or(|preferred| preferred == "*/*" || preferred == "*");
    let expects_json =
        request.wants_json() || (request.ajax() && request.header("x-pjax").is_none() && accepts_anything);

    let response = next.run(request).await;
    let status = response.status();
    if expects_json
        || !(status.is_client_error() || status.is_server_error())
        || response.extensions().get::<JsonErrorResponse>().is_some()
    {
        return response;
    }

    let mut page = match error_page(status).await {
        Ok(page) => Response::new(Html::raw(page)).with_status(status),
        Err(error) => return error.into_response(),
    };
    for (name, value) in response.headers() {
        if name != "content-type" && name != "content-length" {
            page.headers_mut().append(name.clone(), value.clone());
        }
    }
    page
}

/// The page with the title of `resources/views/errors/{status}.blade.php`, translated, and one of
/// nine pictures at random. Statuses without a view of their own keep their reason phrase.
async fn error_page(status: StatusCode) -> laravel::Result<String> {
    let title = match status.as_u16() {
        401 => "Unauthorized",
        402 => "Payment Required",
        403 => "Forbidden",
        404 => "Not Found",
        419 => "Page Expired",
        429 => "Too Many Requests",
        500 => "Server Error",
        503 => "Service Unavailable",
        _ => status.canonical_reason().unwrap_or_default(),
    };
    let title = localization::trans(title).await?;
    let picture = str::random(1).bytes().next().map_or(1, |byte| byte % 9 + 1);
    let gif = crate::http::url::to(&format!("img/vin_diesel/vin_diesel{picture}.webp"));

    Ok(ERROR_PAGE
        .replace("{lang}", &localization::locale().replace('_', "-"))
        .replace("{gif}", &gif)
        .replace("{title}", &crate::php::htmlspecialchars(&title)))
}
