//! The dashboard's `addMeetup` and `removeMeetup`: the user joins a meetup from the picker, or
//! leaves one of theirs. Nothing is recorded or broadcast, as in the PHP component.

use laravel::prelude::*;

use crate::http::requests::input;
use crate::http::url;
use crate::models::{Meetup, User};
use crate::php::validate;

/// `addMeetup`: an unknown or empty choice does nothing; a meetup the user belongs to stays as it is.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let input = input(&request);
    if let Some(id) = validate::integer(input.get("selectedMeetupId")).filter(|id| *id != 0)
        && let Some(meetup) = Meetup::find(id).await?
    {
        meetup.add_member(&user).await?;
    }

    Ok(back(&request))
}

/// `removeMeetup($meetupId)`.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((_, id)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Redirect> {
    if let Ok(id) = id.parse::<i64>()
        && let Some(meetup) = Meetup::find(id).await?
    {
        meetup.remove_member(user.id).await?;
    }

    Ok(back(&request))
}

fn back(request: &Request) -> Redirect {
    let country = request.route("country").unwrap_or_default();
    Redirect::to(url::to(&format!("{country}/dashboard")))
}
