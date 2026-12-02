use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::{has_query_param, query_pairs};
use crate::http::secure_url;
use crate::models::City;

/// The city picker's options, shaped exactly as the PHP app's `CityController::index`.
pub async fn index(request: Request) -> laravel::Result<Json<Vec<CityOption>>> {
    let params = CityParams::from(&request);
    let limited = params.selected.is_none() && !params.with_details;

    let cities = City::query()
        .with(City::country)
        .order_by(City::name)
        // PHP's `whereLike` doesn't escape `%` or `_` in the search either.
        .when_some(params.search, |query, search| {
            query.filter(City::name.like(format!("%{search}%")))
        })
        .when_some(params.selected, |query, ids| query.filter(City::id.is_in(ids)))
        .when(limited, |query| query.limit(10))
        .get()
        .await?;

    Ok(Json(
        cities
            .into_iter()
            .map(|city| CityOption::new(city, params.with_details))
            .collect(),
    ))
}

struct CityParams {
    with_details: bool,
    search: Option<String>,
    selected: Option<Vec<i64>>,
}

impl From<&Request> for CityParams {
    fn from(request: &Request) -> Self {
        let pairs = query_pairs(request);
        let selected_list = values(&pairs, "selected[");
        let selected_plain = values(&pairs, "selected");
        let has_selected = !selected_list.is_empty() || !selected_plain.is_empty();
        let selected = if selected_list.is_empty() {
            selected_plain.last().copied().into_iter().collect()
        } else {
            selected_list
        };

        Self {
            with_details: has_query_param(request, "withDetails"),
            // PHP's truthiness: a blank search and "0" both mean no search.
            search: values(&pairs, "search")
                .last()
                .filter(|search| !search.is_empty() && **search != "0")
                .map(|search| search.to_string()),
            selected: has_selected.then(|| selected.into_iter().filter_map(php_int).collect()),
        }
    }
}

/// The trimmed values of `name`, or of every `name[...]` key when `name` ends in `[`.
fn values<'a>(pairs: &'a [(String, String)], name: &str) -> Vec<&'a str> {
    pairs
        .iter()
        .filter(|(key, _)| {
            if name.ends_with('[') {
                key.starts_with(name)
            } else {
                key == name
            }
        })
        .map(|(_, value)| value.trim())
        .collect()
}

/// `(int) $id` for the values PHP's `is_numeric` accepts; anything else is dropped.
fn php_int(value: &str) -> Option<i64> {
    value.parse::<i64>().ok().or_else(|| {
        value
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .map(|number| number as i64)
    })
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
