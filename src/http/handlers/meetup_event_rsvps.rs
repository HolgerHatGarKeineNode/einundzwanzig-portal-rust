use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value};

use super::meetup_events::{EventOptions, find_event, recalculate_meetup, requested_locale};
use crate::changes::Action;
use crate::http::requests::input;
use crate::localization::trans;
use crate::models::{Attendance, Meetup, MeetupEvent, MeetupEventRsvpTime, MeetupPolicy, RsvpStatus, User};
use crate::php::validate::{Rule, Validator};

/// `MeetupEventController::rsvpStatus`: the user's answer and, when they may see them, the counts.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Json<RsvpPayload>> {
    let event = find_event(&id).await?;

    Ok(Json(RsvpPayload::new(&event, &user).await?))
}

/// `MeetupEventController::rsvp`: any signed-in user answers for themselves, unless the meetup
/// switched sign-ups off.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Query(options): Query<EventOptions>,
    request: Request,
) -> laravel::Result<Json<RsvpPayload>> {
    let mut event = find_event(&id).await?;
    let locale = requested_locale(options.locale.as_ref(), request.header("accept-language"));
    let input = input(&request);
    let status = validate(&input).await?;

    // A usage probe: shipped app builds still call this endpoint, and the user agent names the build.
    tracing::info!(
        meetup_event_id = event.id,
        user_id = user.id,
        user_agent = request.header("user-agent"),
        "REST RSVP received"
    );

    let meetup = event.meetup().first().await?;
    if !meetup.is_some_and(|meetup| meetup.rsvp_enabled) {
        let message = crate::localization::trans("Die Anmeldung ist für dieses Meetup deaktiviert.").await?;
        return Err(laravel::abort_with(422, message));
    }

    let (attendees, might_attendees) = event.rsvp_lists(&user, status);
    let before = event.updated_at;
    event
        .update()
        .attendees(Some(attendees))
        .might_attendees(Some(might_attendees))
        .await?;
    if event.updated_at != before {
        crate::changes::meetup_event(&event, Action::Updated, Some(user.id), locale.as_deref()).await?;
    }
    MeetupEventRsvpTime::record(event.id, user.id).await?;
    recalculate_meetup(event.meetup_id, Some(user.id)).await?;

    let event = find_event(&event.id.to_string()).await?;
    Ok(Json(RsvpPayload::new(&event, &user).await?))
}

/// `RsvpMeetupEventRequest`: `status` is one of the `RsvpStatus` values.
async fn validate(input: &Map<String, Value>) -> laravel::Result<RsvpStatus> {
    let mut validator = Validator::new(input);
    validator
        .check("status", &[Rule::Required, Rule::In(&["attending", "maybe", "none"])])
        .await?;
    validator.finish()?;

    serde_json::from_value(input["status"].clone()).map_err(|_| laravel::abort(500))
}

#[derive(Serialize)]
pub struct RsvpPayload {
    status: RsvpStatus,
    attendees: Option<usize>,
    might_attendees: Option<usize>,
    attendee_names: Option<Vec<String>>,
    nostr_attendees: Option<usize>,
    nostr_might_attendees: Option<usize>,
}

impl RsvpPayload {
    /// `rsvpPayload`: the counts and names follow `Meetup::attendeesVisibleTo`; linked Nostr
    /// answers are merged in, unlinked ones only counted.
    async fn new(event: &MeetupEvent, user: &User) -> laravel::Result<Self> {
        let meetup = event.meetup().first().await?;
        let visible = match &meetup {
            Some(meetup) => attendees_visible_to(meetup, user).await?,
            None => false,
        };
        let attendance = Attendance::of(event).await?;
        let anonymous = trans("Anonym").await?;

        Ok(Self {
            status: attendance.status_for(user.id),
            attendees: visible.then(|| attendance.attendees_count()),
            might_attendees: visible.then(|| attendance.might_attendees_count()),
            attendee_names: visible.then(|| attendance.attendee_names(&anonymous)),
            nostr_attendees: visible.then(|| attendance.nostr_attendees()),
            nostr_might_attendees: visible.then(|| attendance.nostr_might_attendees()),
        })
    }
}

async fn attendees_visible_to(meetup: &Meetup, user: &User) -> laravel::Result<bool> {
    Ok(meetup.attendees_public || MeetupPolicy::update(user, meetup).await?)
}
