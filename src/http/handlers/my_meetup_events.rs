use laravel::prelude::*;

use super::meetup_events::{EventOptions, find_event, fresh_with_tags, requested_locale};
use crate::http::requests::unauthorized;
use crate::http::resources::MeetupEventResource;
use crate::models::{Meetup, MeetupEvent, MeetupEventPolicy, Tag, User};

/// `MeetupEventController::mine`: the events the user created or whose meetup they lead, latest
/// first.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(options): Query<EventOptions>,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    let locale = requested_locale(options.locale.as_ref(), request.header("accept-language"));
    // `scopeEditableBy`: created by the user, or of a meetup the user leads.
    let led = Meetup::query()
        .has_where(Meetup::leaders, User::id.eq(user.id))
        .select_column(Meetup::id);
    let events = MeetupEvent::query()
        .filter(MeetupEvent::created_by.eq(user.id) | MeetupEvent::meetup_id.is_in(led))
        .with(MeetupEvent::tags.query(|tags| tags.order_by(Tag::order_column)))
        .order_by(MeetupEvent::start.desc())
        .get()
        .await?;
    let data: Vec<_> = events
        .iter()
        .map(|event| MeetupEventResource::with_tags(event, locale.as_deref()))
        .collect();

    Ok(Json(serde_json::json!({ "data": data })))
}

/// `MeetupEventController::mineShow`: only for the event's creator or a super admin.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Query(options): Query<EventOptions>,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    let event = find_event(&id).await?;
    if !MeetupEventPolicy::view(&user, &event).await? {
        return Err(unauthorized());
    }
    let locale = requested_locale(options.locale.as_ref(), request.header("accept-language"));

    Ok(Json(
        serde_json::json!({ "data": fresh_with_tags(event.id, locale.as_deref()).await? }),
    ))
}
