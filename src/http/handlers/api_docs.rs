//! Scramble's API reference: `/docs/api` (`scramble.docs.ui`) and `/docs/api.json`
//! (`scramble.docs.document`). Both are public, as the PHP app's `viewApiDocs` gate lets everyone in.
//!
//! `api_docs.json` is a snapshot, not generated from this app: `php artisan scramble:export` of the
//! PHP app at 593480a (dedoc/scramble v0.13.55, APP_URL=https://portal.einundzwanzig.space). It does
//! not follow changes here, so it has to be regenerated or edited by hand whenever an API route, its
//! input or its response changes (P8/P9).

use std::sync::LazyLock;

use laravel::prelude::*;
use laravel::view::Html;
use serde_json::{Value, json};

use crate::http::url;

/// `scramble::scalar` as it renders with the PHP app's `config/scramble.php`.
const VIEWER: &str = include_str!("api_docs.html");

static DOCUMENT: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("api_docs.json")).expect("api_docs.json is the PHP app's OpenAPI document")
});

/// The Scalar viewer with the document inline, as Scramble's view passes it.
pub async fn ui() -> Html {
    Html::raw(VIEWER.replace("{document}", &script_json(&document_with_servers())))
}

pub async fn document() -> Json<Value> {
    Json(document_with_servers())
}

/// `scramble.servers`: the production URL as written and `Local` through `url('api')`, so it
/// follows the host the document is requested on.
fn document_with_servers() -> Value {
    let mut document = DOCUMENT.clone();
    document["servers"] = json!([
        { "url": "https://portal.einundzwanzig.space/api", "description": "Production" },
        { "url": url::to("api"), "description": "Local" },
    ]);

    document
}

/// The escapes of Blade's `@json` that keep a string from closing the `<script>` it is written
/// into (`JSON_HEX_TAG | JSON_HEX_APOS | JSON_HEX_AMP`). These characters only occur inside strings.
fn script_json(value: &Value) -> String {
    value
        .to_string()
        .replace('<', "\\u003C")
        .replace('>', "\\u003E")
        .replace('&', "\\u0026")
        .replace('\'', "\\u0027")
}
