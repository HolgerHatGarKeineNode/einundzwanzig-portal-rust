use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::Serialize;
use serde_json::Value;

use crate::models::Country;
use crate::php;

#[laravel::query]
pub struct CountryFilters {
    search: Option<String>,
    selected: Sometimes<Option<Value>>,
}

/// The country picker's options, shaped exactly as the PHP app's `CountryController::index`.
pub async fn index(Query(filters): Query<CountryFilters>) -> laravel::Result<Json<Vec<CountryResource>>> {
    let like = php::truthy(filters.search.as_deref()).map(|search| format!("%{search}%"));
    let selected = match filters.selected.present() {
        None => None,
        Some(Some(selected @ (Value::Array(_) | Value::Object(_)))) => Some(selected),
        // `whereIn` takes only an array; PHP fails with a TypeError on a single value.
        Some(_) => return Err(laravel::abort(500)),
    };

    let query = Country::query().order_by(Country::name);
    // The PHP query chains `where … or where` without grouping, so SQL's AND binds the selection
    // to the code search only: `name LIKE s OR (code LIKE s AND code IN …) OR id IN …`.
    let query = match (like, selected) {
        (Some(like), Some(selected)) => query.filter(
            Country::name.like(like.clone())
                | (Country::code.like(like) & Country::code.is_in(codes(selected)))
                | Country::id.is_in(php::numeric_ids(Some(selected))),
        ),
        (Some(like), None) => query
            .filter(Country::name.like(like.clone()) | Country::code.like(like))
            .limit(10),
        (None, Some(selected)) => {
            query.filter(Country::code.is_in(codes(selected)) | Country::id.is_in(php::numeric_ids(Some(selected))))
        }
        (None, None) => query.limit(10),
    };

    Ok(Json(query.get().await?.into_iter().map(CountryResource::new).collect()))
}

fn codes(selected: &Value) -> Vec<String> {
    let values: Vec<&Value> = match selected {
        Value::Array(values) => values.iter().collect(),
        Value::Object(values) => values.values().collect(),
        value => vec![value],
    };

    values
        .into_iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The PHP app's `CountryResource`.
#[derive(Serialize)]
pub struct CountryResource {
    id: i64,
    name: String,
    code: String,
    flag: String,
    osm_type: Option<String>,
    osm_id: Option<i64>,
    osm_url: Option<String>,
    osm_name: Option<String>,
    wikidata: Option<String>,
    wikidata_url: Option<String>,
    wikipedia: Option<String>,
    wikipedia_url: Option<String>,
    latitude: Option<Value>,
    longitude: Option<Value>,
}

impl CountryResource {
    fn new(country: Country) -> Self {
        Self {
            flag: crate::http::url::to(&format!("vendor/blade-flags/country-{}.svg", country.code)),
            osm_url: country.osm_url(),
            wikidata_url: country.wikidata_url(),
            wikipedia_url: country.wikipedia_url(),
            latitude: country.latitude.map(php::json::float),
            longitude: country.longitude.map(php::json::float),
            id: country.id,
            name: country.name,
            code: country.code,
            osm_type: country.osm_type,
            osm_id: country.osm_id,
            osm_name: country.osm_name,
            wikidata: country.wikidata,
            wikipedia: country.wikipedia,
        }
    }
}
