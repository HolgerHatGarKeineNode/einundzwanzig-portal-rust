//! `lang_country.switch`: stefro/laravel-lang-country's `GET change_lang_country/{lang_country}`,
//! the target of the language picker.

use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::session::Session;

use crate::localization::{is_allowed_lang_country, set_all_sessions};
use crate::models::User;

/// `language.selector`'s `lang_country_chosen` mark followed by `LangCountrySwitchController::switch`:
/// an allowed `xx-YY` becomes the session's language and the signed-in user's, and either way the
/// visitor goes back to the page they came from.
pub async fn show(
    auth: Auth<User>,
    session: Session,
    Params(lang_country): Params<String>,
) -> laravel::Result<Redirect> {
    if !is_allowed_lang_country(&lang_country) {
        return Ok(Redirect::back());
    }

    session.put("lang_country_chosen", &lang_country);
    set_all_sessions(&session, &lang_country);

    if let Some(mut user) = auth.user().await? {
        user.save_lang_country(&lang_country).await?;
    }

    Ok(Redirect::back())
}
