//! Signing in and out: the login page with Nostr (NIP-07) and LNURL-auth, the mobile app's
//! NIP-55 and token flows, and logout.

pub mod lightning;
pub mod login;
pub mod logout;
pub mod mobile;
pub mod mobile_tokens;

use base64::Engine;
use laravel::prelude::*;
use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};

use crate::localization::Domain;

/// The `400` every failed wallet or signer callback answers with, the PHP controllers' shape.
pub fn error(reason: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({ "status": "ERROR", "reason": reason })),
    )
        .into_response()
}

/// The session key `redirect()->guest()` remembers the page a guest wanted under.
pub const INTENDED: &str = "url.intended";

/// `redirect()->intended($fallback)`: the remembered page, spent, else the fallback.
pub fn intended(request: &Request, fallback: String) -> laravel::Result<String> {
    Ok(request.session()?.pull::<String>(INTENDED).unwrap_or(fallback))
}

/// `str(session('lang_country', config('app.domain_country')))->after('-')->lower()`: the
/// country the dashboard link after a login carries.
pub fn session_country(request: &Request) -> laravel::Result<String> {
    let lang_country = request
        .session()?
        .get::<String>("lang_country")
        .unwrap_or_else(|| Domain::current().country);

    Ok(lang_country
        .split_once('-')
        .map_or(lang_country.as_str(), |(_, country)| country)
        .to_lowercase())
}

/// The LNURL as a QR code, error correction `H` as in the PHP app, as an SVG data URL. The PHP
/// app merged the domain's logo into a PNG; that is for the design pass.
pub fn lightning_qr_code(lnurl: &str) -> String {
    let code = QrCode::with_error_correction_level(lnurl, EcLevel::H).expect("an LNURL fits a QR code");
    let image = code
        .render::<svg::Color<'_>>()
        .min_dimensions(300, 300)
        .quiet_zone(false)
        .build();

    format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(image)
    )
}
