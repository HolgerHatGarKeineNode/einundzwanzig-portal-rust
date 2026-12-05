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
    required: Option<String>,
}

/// The city forms ask with `required=1` (a77ffed): the pick is their only source of coordinates,
/// so an outage answers `503` instead of reading as "nothing found".
pub async fn index(Query(search): Query<PlaceSearch>) -> laravel::Result<Response> {
    let query = search.q.unwrap_or_default();
    let found = osm::try_search(&query, search.country.as_deref(), LIMIT, None).await?;
    let required = search.required.as_deref().is_some_and(|flag| flag == "1");
    if found.failed && required {
        return Ok(Json(Vec::<Place>::new()).into_response().with_status(503));
    }

    Ok(Json(found.places).into_response())
}
