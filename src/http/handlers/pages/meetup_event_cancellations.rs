//! The form's `cancel()` and `uncancel()`: an event called off stays in the calendar feed as
//! cancelled, so subscribers learn about it, which deleting it would not tell them. Both stay on
//! the form, where the organiser usually writes next why the event was called off.

use laravel::prelude::*;
use laravel::time::Timestamp;

use super::meetup_event_forms::{authorize, belonging_to};
use crate::changes::Action;
use crate::http::handlers::meetup_events::recalculate_meetup;
use crate::localization::trans;
use crate::models::{Meetup, MeetupEvent, User};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    meetup: Meetup,
    meetup_event: MeetupEvent,
    request: Request,
) -> laravel::Result<Redirect> {
    let now = crate::php::date::stored_now()?;
    let message = "Event abgesagt. Abonnenten des Kalenders werden informiert.";

    switch(&request, &user, &meetup, meetup_event, Some(now), message).await
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    meetup: Meetup,
    meetup_event: MeetupEvent,
    request: Request,
) -> laravel::Result<Redirect> {
    let message = "Absage zurückgenommen. Abonnenten des Kalenders werden informiert.";

    switch(&request, &user, &meetup, meetup_event, None, message).await
}

/// Moves the event to the wanted state; an event already in it is left alone, without a message.
async fn switch(
    request: &Request,
    user: &User,
    meetup: &Meetup,
    meetup_event: MeetupEvent,
    cancelled_at: Option<Timestamp>,
    message: &str,
) -> laravel::Result<Redirect> {
    let country = authorize(request, user, meetup).await?;
    let event = belonging_to(meetup_event, meetup)?;
    let redirect = Redirect::to(crate::http::url::to(&format!(
        "{country}/meetup/{}/events/{}/edit",
        meetup.id, event.id
    )));
    if event.cancelled_at.is_some() == cancelled_at.is_some() {
        return Ok(redirect);
    }

    set_cancelled(event, cancelled_at, user).await?;
    Ok(redirect.with("status", trans(message).await?))
}

/// `update(['cancelled_at' => ...])`: the touch of `updated_at` and the model's sequence offset
/// raise the feed's `SEQUENCE`, which is what makes a calendar client take the new state.
async fn set_cancelled(mut event: MeetupEvent, cancelled_at: Option<Timestamp>, user: &User) -> laravel::Result<()> {
    event.update().cancelled_at(cancelled_at).await?;
    crate::changes::meetup_event(&event, Action::Updated, Some(user.id), None).await?;
    recalculate_meetup(event.meetup_id, Some(user.id)).await
}
