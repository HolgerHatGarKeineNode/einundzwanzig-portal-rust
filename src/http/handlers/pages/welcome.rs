use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::pages::choosers::{self, CountryOption, LanguageOption, RegionChooser};
use crate::http::pages::{Seo, Visit, seo};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Welcome {
    seo: Seo,
    meetups_url: String,
    map_url: String,
    dashboard_url: String,
    languages: Vec<LanguageOption>,
    countries: Vec<CountryOption>,
    country_urls: std::collections::BTreeMap<String, String>,
    /// The welcome page has no region variant, so the chooser never shows there.
    region_chooser: Option<RegionChooser>,
}

pub async fn show(request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let countries = choosers::countries().await?;
    // `country.chooser` sends a page without a `{country}` segment to itself with `?country=`.
    let country_urls = countries
        .iter()
        .map(|country| {
            (
                country.code.clone(),
                crate::http::url::to(&format!("welcome?country={}", country.code)),
            )
        })
        .collect();

    Ok(inertia::render(
        "Welcome",
        Welcome {
            seo: Seo::new(&visit, seo::WELCOME).await?,
            meetups_url: choosers::country_or_region_url(&visit, "meetups"),
            map_url: choosers::country_or_region_url(&visit, "map"),
            dashboard_url: crate::http::url::to(&format!("{}/dashboard", visit.session_country())),
            languages: choosers::languages(),
            countries,
            country_urls,
            region_chooser: None,
        },
    ))
}
