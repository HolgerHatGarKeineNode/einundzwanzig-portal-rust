//! The pickers of the page shell: language, country and region.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{Visit, country_is};
use crate::localization::{self, Domain, languages::LANGUAGES};
use crate::models::Region;

/// The PHP app's `WW\Countries` list, `ISO|English name`, in its order.
const WORLD_COUNTRIES: &str = include_str!("countries.txt");

#[derive(Debug, Clone, Serialize)]
pub struct LanguageOption {
    pub value: &'static str,
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CountryOption {
    pub code: String,
    pub name: String,
    pub flag: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RegionOption {
    pub id: i64,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionChooser {
    pub regions: Vec<RegionOption>,
    pub selected: Option<String>,
    pub urls: BTreeMap<String, String>,
    pub all_url: String,
}

/// `language.selector`: every `xx-YY` of every language, `Deutsch (DE)`, switching through
/// `lang_country.switch`.
pub fn languages() -> Vec<LanguageOption> {
    LANGUAGES
        .iter()
        .flat_map(|language| {
            language.countries.iter().map(|lang_country| LanguageOption {
                value: lang_country,
                label: format!(
                    "{} ({})",
                    language.name,
                    lang_country.split('-').nth(1).unwrap_or_default()
                ),
                url: crate::http::url::to(&format!("change_lang_country/{lang_country}")),
            })
        })
        .collect()
}

/// `country.chooser`: the WW list with names in the viewer's language, English where the
/// language has none, each with its `blade-flags` flag.
pub async fn countries() -> laravel::Result<Vec<CountryOption>> {
    let mut options = Vec::new();
    for line in WORLD_COUNTRIES.lines() {
        let Some((iso, english)) = line.split_once('|') else {
            continue;
        };
        let key = format!("countries.{iso}");
        let name = localization::trans(&key).await?;

        let code = iso.to_lowercase();
        options.push(CountryOption {
            flag: crate::http::url::to(&format!("vendor/blade-flags/country-{code}.svg")),
            code,
            name: if name == key { english.to_owned() } else { name },
        });
    }
    Ok(options)
}

/// `region.chooser` on a page with a region variant (`meetups`, `map`, `cities`): the country's
/// regions by name, or `None` when it has none.
pub async fn region_chooser(visit: &Visit, page: &str) -> laravel::Result<Option<RegionChooser>> {
    let regions = Region::query()
        .has_where(Region::country, country_is(&visit.country))
        .order_by(Region::name.asc())
        .get()
        .await?;
    if regions.is_empty() {
        return Ok(None);
    }

    let urls = regions
        .iter()
        .map(|region| (region.code.clone(), visit.url(&format!("{}/{page}", region.code))))
        .collect();

    Ok(Some(RegionChooser {
        regions: regions
            .into_iter()
            .map(|region| RegionOption {
                id: region.id,
                code: region.code,
                name: region.name,
            })
            .collect(),
        selected: visit.region_code().map(str::to_owned),
        urls,
        all_url: visit.url(page),
    }))
}

/// `country_or_region_route`: the page in the URL's country, else in the chosen language's, with
/// the region of the URL or of the portal's domain when it belongs to that country.
pub fn country_or_region_url(visit: &Visit, page: &str) -> String {
    let country = visit.link_country();
    let region = visit
        .region_code()
        .filter(|_| visit.country_in_path)
        .map(str::to_owned)
        .or_else(|| {
            let domain = Domain::current();
            domain.region.filter(|_| country == domain.country)
        });

    match region {
        Some(region) => crate::http::url::to(&format!("{country}/{region}/{page}")),
        None => crate::http::url::to(&format!("{country}/{page}")),
    }
}
