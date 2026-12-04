//! The edit page's address field: `updatedSlug()` and `slugFromName()`, which normalise what was
//! typed and say at once whether the address is free, before the save does (issue #167). With a
//! `name` it also answers the name's slug, which hides "Aus dem Namen erzeugen" when it is the
//! slug already.

use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value};

use super::meetup_event_forms::authorize;
use crate::http::requests::meetup::{changed_slug, check_slug};
use crate::models::{Meetup, User};
use crate::php::validate::Validator;

#[laravel::query]
pub struct SlugQuery {
    pub slug: Option<String>,
    pub name: Option<String>,
}

#[derive(Serialize)]
pub struct SlugCheck {
    slug: String,
    error: Option<String>,
    name_slug: Option<String>,
}

/// The slug as the save would store it, and the first message its rules give; none while it is
/// the meetup's own.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    meetup: Meetup,
    Query(query): Query<SlugQuery>,
    request: Request,
) -> laravel::Result<Json<SlugCheck>> {
    authorize(&request, &user, &meetup).await?;
    let name_slug = query.name.as_deref().map(crate::php::slug::slug);
    let typed = Map::from_iter([("slug".to_owned(), Value::from(query.slug.unwrap_or_default()))]);
    let Some(slug) = changed_slug(&typed, &meetup.slug) else {
        return Ok(Json(SlugCheck {
            slug: meetup.slug,
            error: None,
            name_slug,
        }));
    };

    let input = Map::from_iter([("slug".to_owned(), Value::from(slug.clone()))]);
    let mut validator = Validator::new(&input);
    check_slug(&mut validator, &input, meetup.id).await?;
    let error = validator.messages().into_iter().next().map(|(_, message)| message);

    Ok(Json(SlugCheck { slug, error, name_slug }))
}
