//! `CreateMeetupEventTool`, `UpdateMeetupEventTool`, `ListMyMeetupEventsTool` and
//! `ShowMyMeetupEventTool`.

use laravel::prelude::*;
use serde_json::Value;

use super::resolve::{self, Scope};
use super::{Args, Outcome, ToolError, error, event_tags, present};
use crate::changes::Action;
use crate::http::handlers::meetup_events::{self as handlers, set_fields};
use crate::http::requests::meetup_event::{self as requests, EventFields};
use crate::http::resources::MeetupEventResource;
use crate::models::{Meetup, MeetupEvent, MeetupEventPolicy, MeetupPolicy, Tag, User};

pub async fn create(mut args: Args, user: &User) -> Result<Outcome, ToolError> {
    if !MeetupEventPolicy::create(user) {
        return error("Nicht berechtigt, einen Meetup-Termin anzulegen.");
    }
    if !present(args.get("meetup_id")) {
        match resolve::in_scope(&Scope::meetups_led_by(user), &args, "Meetups", "meetup").await? {
            Ok(id) => {
                args.insert("meetup_id".to_owned(), Value::from(id));
            }
            Err(message) => return error(message),
        }
    }
    // Leaders and the creator only, also when `meetup_id` was sent and skipped the scope above.
    let target = match super::key(args.get("meetup_id"))? {
        Some(id) => Meetup::find(id).await?,
        None => None,
    };
    let allowed = match &target {
        Some(meetup) => MeetupPolicy::update(user, meetup).await?,
        None => false,
    };
    if !allowed {
        return error("Nur Leader oder der Ersteller dürfen Termine für dieses Meetup anlegen.");
    }
    let fields = requests::validate(&args, false).await?;
    let tags = match event_tags::resolve_argument(&args).await? {
        Some(Err(message)) => return error(message),
        Some(Ok(tags)) => Some(tags),
        None => None,
    };

    let series = fields.recurrence_type.flatten().is_some() && fields.recurrence_end_date.flatten().is_some();
    if series {
        let events = handlers::create_series(&fields, user.id, None).await?;
        let mut data = Vec::with_capacity(events.len());
        for event in &events {
            if let Some(tags) = &tags {
                event_tags::sync(event, tags).await?;
            }
            data.push(handlers::fresh_with_tags(event.id, None).await?);
        }
        return super::json(data);
    }

    let event = set_fields!(MeetupEvent::create().created_by(Some(user.id)), &fields).await?;
    crate::changes::meetup_event(&event, Action::Created, Some(user.id), None).await?;
    handlers::recalculate_meetup(event.meetup_id, Some(user.id)).await?;
    if let Some(tags) = &tags {
        event_tags::sync(&event, tags).await?;
    }

    super::json(handlers::fresh_with_tags(event.id, None).await?)
}

pub async fn update(mut args: Args, user: &User) -> Result<Outcome, ToolError> {
    let Some(mut event) = find(&args).await? else {
        return error("Meetup-Termin nicht gefunden.");
    };
    if !MeetupEventPolicy::update(user, &event).await? {
        return error(
            "Nur der Ersteller des Termins, ein Leader des Meetups oder ein Super-Admin darf diesen Meetup-Termin ändern.",
        );
    }
    if let Some(message) = resolve::merge_foreign_key(
        &mut args,
        "meetup",
        "meetup_id",
        &Scope::meetups_led_by(user),
        "Meetups",
        false,
    )
    .await?
    {
        return error(message);
    }
    // `(new UpdateMeetupEventRequest)->rules()`, without the request's `messages()`.
    let fields = super::without_custom_messages(
        requests::validate(&args, true).await,
        &[("meetup_id", "Das angegebene Meetup existiert nicht.", "exists")],
    )
    .await?;
    // Moving the date asks the target meetup like creating one there does (security fix F2; the PHP
    // tool checked only the event, so a date could be moved into any meetup by id).
    if let Some(target) = fields.meetup_id.filter(|id| *id != event.meetup_id) {
        let allowed = match Meetup::find(target).await? {
            Some(meetup) => MeetupPolicy::update(user, &meetup).await?,
            None => false,
        };
        if !allowed {
            return error("Nur Leader oder der Ersteller dürfen Termine in dieses Meetup verschieben.");
        }
    }
    let tags = match event_tags::resolve_argument(&args).await? {
        Some(Err(message)) => return error(message),
        Some(Ok(tags)) => Some(tags),
        None => None,
    };

    let before = event.updated_at;
    set_fields!(event.update(), &fields).await?;
    if event.updated_at != before {
        crate::changes::meetup_event(&event, Action::Updated, Some(user.id), None).await?;
    }
    handlers::recalculate_meetup(event.meetup_id, Some(user.id)).await?;
    if let Some(tags) = &tags {
        event_tags::sync(&event, tags).await?;
    }

    super::json(handlers::fresh_with_tags(event.id, None).await?)
}

pub async fn list_mine(user: &User) -> Result<Outcome, ToolError> {
    if !MeetupEventPolicy::view_any(user) {
        return error("Nicht authentifiziert.");
    }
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

    super::json(
        events
            .iter()
            .map(|event| MeetupEventResource::with_tags(event, None))
            .collect::<Vec<_>>(),
    )
}

pub async fn show_mine(args: Args, user: &User) -> Result<Outcome, ToolError> {
    let Some(event) = find(&args).await? else {
        return error("Meetup-Termin nicht gefunden.");
    };
    if !MeetupEventPolicy::view(user, &event).await? {
        return error("Nur der Ersteller oder ein Super-Admin darf diesen Meetup-Termin sehen.");
    }

    super::json(handlers::fresh_with_tags(event.id, None).await?)
}

/// `MeetupEvent::find($request->get('id'))`.
async fn find(args: &Args) -> Result<Option<MeetupEvent>, ToolError> {
    Ok(match super::key(args.get("id"))? {
        Some(id) => MeetupEvent::find(id).await?,
        None => None,
    })
}
