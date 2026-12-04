//! `settings.profile`: the name, the npub, the timezone chooser, the language selector, and
//! deleting the account (`settings.delete-user-form`).

use laravel::auth::Auth;
use laravel::inertia::{self, Page};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use super::{SettingsNav, settings_url};
use crate::http::pages::choosers::{self, LanguageOption};
use crate::http::pages::{Seo, Visit, seo};
use crate::http::redirect_page::RedirectPage;
use crate::localization;
use crate::models::User;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    seo: Seo,
    nav: SettingsNav,
    name: String,
    /// Null for an account without one, which gets a link to "Konten verbinden" instead.
    npub: Option<String>,
    /// The timezone this request shows times in, preselected as `config('app.timezone')` was.
    timezone: String,
    timezones: &'static [&'static str],
    languages: Vec<LanguageOption>,
    update_url: String,
    timezone_url: String,
}

pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;

    Ok(inertia::render(
        "Settings/Profile",
        Profile {
            seo: Seo::new(&visit, seo::SETTINGS_PROFILE).await?,
            nav: SettingsNav::of(&visit),
            npub: user.npub().map(str::to_owned),
            name: user.name,
            timezone: localization::timezone(),
            timezones: crate::ics::php_timezones(),
            languages: choosers::languages(),
            update_url: settings_url(&visit, "profile"),
            timezone_url: settings_url(&visit, "timezone"),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(255))]
    name: String,
}

/// `updateProfileInformation`. The e-mail field is hidden in the PHP form, which still sent the
/// stored address back unchanged; only the name is taken here.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    update!(user { name: form.name }).await?;
    inertia::flash("status", "profile-updated")?;

    Ok(Redirect::back())
}

/// The untranslated confirmation word. Always accepted, so a locale switch between rendering the
/// dialog and submitting it cannot lock anyone out.
const CONFIRMATION_WORD: &str = "DELETE";

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteAccount {
    confirmation: Option<String>,
}

/// `deleteUser`: typing the confirmation word confirms it, never a password, which no account signs
/// in with; signed out, then the account is deleted. Both messages are the PHP app's translated ones.
pub async fn destroy(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<DeleteAccount>,
) -> laravel::Result<RedirectPage> {
    let Some(typed) = form.confirmation else {
        invalid!(confirmation => localization::trans_with("validation.required", &[("attribute", "confirmation")]).await?);
    };
    let word = localization::trans(CONFIRMATION_WORD).await?;
    let typed = typed.to_uppercase();
    if typed != CONFIRMATION_WORD && typed != word.to_uppercase() {
        invalid!(confirmation => localization::trans_with("Please type :word to confirm.", &[("word", &word)]).await?);
    }

    auth.logout().await?;
    user.delete().await?;

    Ok(RedirectPage::to(crate::http::url::to("/")))
}
