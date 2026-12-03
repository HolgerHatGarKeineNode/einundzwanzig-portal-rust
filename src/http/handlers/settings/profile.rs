//! `settings.profile`: the name, the timezone chooser, the language selector, and deleting the
//! account (`settings.delete-user-form`).

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page};
use laravel::model::update;
use laravel::prelude::*;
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

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteAccount {
    #[validate(required, current_password)]
    password: Password,
}

/// `deleteUser`: the password confirms it; signed out, then the account is deleted.
pub async fn destroy(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    Valid(_form): Valid<DeleteAccount>,
) -> laravel::Result<RedirectPage> {
    auth.logout().await?;
    user.delete().await?;

    Ok(RedirectPage::to(crate::http::url::to("/")))
}
