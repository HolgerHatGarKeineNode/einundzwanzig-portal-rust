//! The search behind the OpenStreetMap place picker (the PHP app's `osm.place-picker` component,
//! whose `search()` ran on the server for the same reason: Nominatim wants one identified client
//! and a cache, not every browser on its own).

use laravel::prelude::*;

use crate::osm::{self, Place};

/// `osm.place-picker`'s `$results`: at most five hits.
const LIMIT: u32 = 5;

#[laravel::query]
pub struct PlaceSearch {
    q: Option<String>,
    country: Option<String>,
}

pub async fn index(Query(search): Query<PlaceSearch>) -> laravel::Result<Json<Vec<Place>>> {
    let query = search.q.unwrap_or_default();
    let places = osm::search(&query, search.country.as_deref(), LIMIT).await?;

    Ok(Json(places))
}
