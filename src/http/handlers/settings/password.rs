use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Serialize;

use super::{SettingsNav, settings_url};
use crate::http::pages::{Seo, Visit, seo};
use crate::models::User;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PasswordPage {
    seo: Seo,
    nav: SettingsNav,
    update_url: String,
}

/// `settings.password`: routed in the PHP app, though its navigation item is commented out.
pub async fn show(request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;

    Ok(inertia::render(
        "Settings/Password",
        PasswordPage {
            seo: Seo::new(&visit, seo::SETTINGS_PASSWORD).await?,
            nav: SettingsNav::of(&visit),
            update_url: settings_url(&visit, "password"),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed)]
    password: Password,
}

/// `updatePassword`: `current_password`, then `Password::defaults()` (eight characters) and
/// `confirmed`. A user who signs in with Nostr or Lightning has no password to confirm.
pub async fn update(auth: Auth<User>, Valid(form): Valid<UpdatePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;
    inertia::flash("status", "password-updated")?;

    Ok(Redirect::back())
}
