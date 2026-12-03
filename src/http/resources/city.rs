use serde::Serialize;
use serde_json::Value;

use crate::models::City;
use crate::php;

/// The PHP app's `CityResource`, with `HasOsmReference`'s three link accessors.
#[derive(Serialize)]
pub struct CityResource {
    id: i64,
    country_id: i64,
    region_id: Option<i64>,
    name: String,
    slug: String,
    longitude: Value,
    latitude: Value,
    population: Option<i64>,
    population_date: Option<String>,
    osm_type: Option<String>,
    osm_id: Option<i64>,
    osm_url: Option<String>,
    osm_name: Option<String>,
    osm_address: Option<String>,
    osm_lat: Option<Value>,
    osm_lon: Option<Value>,
    wikidata: Option<String>,
    wikidata_url: Option<String>,
    wikipedia: Option<String>,
    wikipedia_url: Option<String>,
    created_by: Option<i64>,
    created_at: Option<String>,
    created_at_iso: Option<String>,
    updated_at: Option<String>,
    updated_at_iso: Option<String>,
}

impl CityResource {
    pub fn new(city: &City) -> Self {
        let decimal = |value: &Option<laravel::numeric::Decimal>| {
            value
                .as_ref()
                .and_then(|value| value.to_string().parse::<f64>().ok())
                .map(php::json::float)
        };

        Self {
            id: city.id,
            country_id: city.country_id,
            region_id: city.region_id,
            name: city.name.clone(),
            slug: city.slug.clone(),
            longitude: php::json::float(city.longitude),
            latitude: php::json::float(city.latitude),
            population: city.population,
            population_date: city.population_date.clone(),
            osm_type: city.osm_type.clone(),
            osm_id: city.osm_id,
            osm_url: osm_url(city.osm_type.as_deref(), city.osm_id),
            osm_name: city.osm_name.clone(),
            osm_address: city.osm_address.clone(),
            osm_lat: decimal(&city.osm_lat),
            osm_lon: decimal(&city.osm_lon),
            wikidata: city.wikidata.clone(),
            wikidata_url: wikidata_url(city.wikidata.as_deref()),
            wikipedia: city.wikipedia.clone(),
            wikipedia_url: wikipedia_url(city.wikipedia.as_deref()),
            created_by: city.created_by,
            created_at: city.created_at.as_ref().map(php::date::json),
            created_at_iso: city.created_at.as_ref().map(php::date::iso8601),
            updated_at: city.updated_at.as_ref().map(php::date::json),
            updated_at_iso: city.updated_at.as_ref().map(php::date::iso8601),
        }
    }
}

/// `osmUrl`: the permanent link, once type and id are both set.
pub fn osm_url(kind: Option<&str>, id: Option<i64>) -> Option<String> {
    match (kind, id) {
        (Some(kind), Some(id)) if !kind.is_empty() && id != 0 => {
            Some(format!("https://www.openstreetmap.org/{kind}/{id}"))
        }
        _ => None,
    }
}

/// `wikidataUrl`.
pub fn wikidata_url(wikidata: Option<&str>) -> Option<String> {
    wikidata
        .filter(|id| !id.is_empty() && *id != "0")
        .map(|id| format!("https://www.wikidata.org/wiki/{id}"))
}

/// `wikipediaUrl`: an OSM tag such as `de:Berlin` as the article's URL.
pub fn wikipedia_url(wikipedia: Option<&str>) -> Option<String> {
    let (language, title) = wikipedia?.split_once(':')?;
    let (language, title) = (php::trim(language), php::trim(title));
    if language.is_empty() || title.is_empty() {
        return None;
    }

    Some(format!(
        "https://{}.wikipedia.org/wiki/{}",
        php::rawurlencode(language),
        php::rawurlencode(&title.replace(' ', "_"))
    ))
}
