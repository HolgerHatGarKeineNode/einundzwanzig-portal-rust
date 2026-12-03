use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Serialize;

use super::SettingsNav;
use crate::http::pages::{Seo, Visit, seo};

#[derive(Serialize)]
struct Appearance {
    seo: Seo,
    nav: SettingsNav,
}

/// `settings.appearance`: light, dark or system, kept in the browser only.
pub async fn show(request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;

    Ok(inertia::render(
        "Settings/Appearance",
        Appearance {
            seo: Seo::new(&visit, seo::SETTINGS_APPEARANCE).await?,
            nav: SettingsNav::of(&visit),
        },
    ))
}
