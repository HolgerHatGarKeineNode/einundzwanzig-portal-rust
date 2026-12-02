use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::Serialize;
use serde_json::Value;

use crate::http::secure_url;
use crate::models::City;
use crate::php;

/// The query of `CityController::index`, read as PHP reads it: a blank `withDetails` or
/// `selected` still counts as sent, and `selected` may be one id or a list.
#[laravel::query]
pub struct CityFilters {
    search: Option<String>,
    #[serde(rename = "withDetails")]
    with_details: Sometimes<Option<Value>>,
    selected: Sometimes<Option<Value>>,
}

/// The city picker's options, shaped exactly as the PHP app's `CityController::index`.
pub async fn index(Query(filters): Query<CityFilters>) -> laravel::Result<Json<Vec<CityOption>>> {
    let with_details = !filters.with_details.is_missing();
    // PHP's truthiness: a blank search and "0" both mean no search.
    let search = filters.search.filter(|search| search != "0");
    let selected = filters.selected.present().map(numeric_ids);
    let limited = selected.is_none() && !with_details;

    let cities = City::query()
        .with(City::country)
        .order_by(City::name)
        // PHP's `whereLike` doesn't escape `%` or `_` in the search either.
        .when_some(search, |query, search| {
            query.filter(City::name.like(format!("%{search}%")))
        })
        .when_some(selected, |query, ids| query.filter(City::id.is_in(ids)))
        .when(limited, |query| query.limit(10))
        .get()
        .await?;

    Ok(Json(
        cities
            .into_iter()
            .map(|city| CityOption::new(city, with_details))
            .collect(),
    ))
}

/// `FiltersNumericIds::numericIds`: the values of `selected` that PHP's `is_numeric` accepts, cast with `(int)`.
fn numeric_ids(selected: &Option<Value>) -> Vec<i64> {
    let values: Vec<&Value> = match selected {
        None => Vec::new(),
        Some(Value::Array(values)) => values.iter().collect(),
        Some(Value::Object(values)) => values.values().collect(),
        Some(value) => vec![value],
    };

    values
        .into_iter()
        .filter_map(Value::as_str)
        .filter_map(php::int)
        .collect()
}

#[derive(Serialize)]
pub struct CityOption {
    id: i64,
    name: String,
    country_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    flag: Option<String>,
    country: CountryOption,
}

#[derive(Serialize)]
pub struct CountryOption {
    id: i64,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
}

impl CityOption {
    fn new(city: City, with_details: bool) -> Self {
        let country = &*city.country;

        Self {
            id: city.id,
            country_id: city.country_id,
            flag: with_details.then(|| secure_url(&format!("vendor/blade-flags/country-{}.svg", country.code))),
            country: CountryOption {
                id: country.id,
                name: country.name.clone(),
                code: with_details.then(|| country.code.clone()),
            },
            name: city.name,
        }
    }
}
