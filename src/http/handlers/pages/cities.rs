//! `cities.index` and `cities.index-region`: the cities of a country or region.

use laravel::inertia::{self, Page};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::pages::choosers::{self, RegionChooser};
use crate::http::pages::{self, ListQuery, Seo, Visit, country_is, seo};
use crate::models::{City, User};

const PER_PAGE: u64 = 15;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CitiesIndex {
    seo: Seo,
    cities: Paginator<CityRow>,
    search: String,
    region_name: Option<String>,
    region_chooser: Option<RegionChooser>,
    create_url: Option<String>,
}

#[derive(Serialize)]
struct CityRow {
    id: i64,
    name: String,
    country: Option<String>,
    region: Option<String>,
    population: Option<i64>,
    population_date: Option<String>,
    /// The creator's display name: never an e-mail address, a key shortened.
    created_by: Option<String>,
    edit_url: Option<String>,
}

/// Both `cities.index` and `cities.index-region`; the visit reads the region from the route.
pub async fn index(Query(query): Query<ListQuery>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let region = visit.region().await?;
    let search = query.search();

    let mut cities = City::query()
        .with((City::country, City::region, City::creator))
        .has_where(City::country, country_is(&visit.country));
    if let Some(region) = &region {
        cities = cities.filter(City::region_id.eq(region.id));
    }
    if let Some(pattern) = pages::like_pattern(&search) {
        cities = cities.filter(City::name.like(pattern));
    }
    let page = cities
        .order_by(City::name.asc())
        .order_by(City::id.asc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    // Any signed-in viewer may enrich any city, so the PHP list linked every row for them.
    let rows = page
        .items()
        .iter()
        .map(|city| CityRow {
            id: city.id,
            name: city.name.clone(),
            country: Some(city.country.name.clone()),
            region: city.region.as_ref().map(|region| region.name.clone()),
            population: city.population,
            population_date: city.population_date.clone(),
            created_by: city.creator.as_ref().and_then(User::display_name),
            edit_url: visit.signed_in_url(&format!("city-edit/{}", city.id)),
        })
        .collect();

    Ok(inertia::render(
        "Cities/Index",
        CitiesIndex {
            seo: Seo::new(&visit, seo::CITIES_INDEX).await?,
            cities: pages::with_rows(page, rows),
            search,
            region_name: region.map(|region| region.name),
            region_chooser: choosers::region_chooser(&visit, "cities").await?,
            create_url: visit.signed_in_url("city-create"),
        },
    ))
}
