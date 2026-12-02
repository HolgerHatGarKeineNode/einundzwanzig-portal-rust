use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::localization::{self, Domain, preferred_lang_country};
use crate::models::User;

/// The PHP app's `DomainMiddleware` followed by lang-country's `LangCountrySession`: the host picks
/// the portal, a first visit stores the browser's or the portal's language in the session, and the
/// session's `locale` becomes the app locale.
#[middleware]
pub async fn localize(request: Request, next: Next) -> laravel::Result<Response> {
    // Symfony's `getHost` lowercases the host.
    let domain = Domain::for_host(&request.host().to_ascii_lowercase());
    let session = request.session()?;

    let mut browser = None;
    if !session.has("lang_country") {
        browser = preferred_lang_country(request.header("accept-language"));
        session.put("lang_country", browser.unwrap_or(&domain.lang_country));
    }
    if !session.has("locale") {
        let locale = browser.map_or(domain.locale.as_str(), |lang_country| {
            lang_country.split('-').next().unwrap_or(lang_country)
        });
        session.put("locale", locale);
    }

    let locale = session.get::<String>("locale").unwrap_or_else(|| domain.locale.clone());
    localization::set_locale(&locale);
    domain.remember();

    Ok(next.run(request).await)
}

/// The PHP app's `SetTimezone`: the signed-in user's timezone, or Berlin time for guests.
#[middleware]
pub async fn set_timezone(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let timezone = auth
        .user()
        .await?
        .map(|user| user.timezone)
        .filter(|timezone| !timezone.is_empty());
    localization::set_timezone(timezone.as_deref().unwrap_or(localization::GUEST_TIMEZONE));

    Ok(next.run(request).await)
}

/// The PHP app's `SetApiLocale`: API messages are English, the app locale stays as configured.
#[middleware]
pub async fn set_api_locale(request: Request, next: Next) -> Response {
    localization::set_translator_locale("en");

    next.run(request).await
}
