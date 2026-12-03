//! The PHP app's `ChangeRecorder`: every write to a public API resource becomes an `api_changes`
//! row, a `ResourceChanged` broadcast, and for the resources webhooks may subscribe to, one
//! `webhook_deliveries` row and delivery job per eligible subscription.

mod webhooks;

use laravel::broadcast::{Broadcast, Channel};
use laravel::event::Event;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::config::change_log::ChangeLogConfig;
use crate::http::resources::{
    CityResource, CourseEventResource, CourseResource, LecturerResource, MeetupEventResource, MeetupResource,
};
use crate::models::{
    ApiChange, City, Country, Course, CourseEvent, Lecturer, Meetup, MeetupEvent, Tag, WebhookDelivery,
    WebhookSubscription,
};

pub(crate) use webhooks::resolve_public_host;
pub use webhooks::{DeliverWebhook, is_public_url};

/// `ChangeRecorder::MAX_BROADCAST_BYTES`: a larger payload is broadcast without its data.
const MAX_BROADCAST_BYTES: usize = 10_000;
/// `einundzwanzig.webhooks.allowed_resources`.
pub const WEBHOOK_RESOURCES: [&str; 2] = ["meetup", "meetup-event"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Created,
    Updated,
    Deleted,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Created => "created",
            Action::Updated => "updated",
            Action::Deleted => "deleted",
        }
    }
}

/// One change, as a resource describes it to the recorder.
pub struct Change {
    pub resource: &'static str,
    pub id: i64,
    pub action: Action,
    /// The resource's API representation after the write; `None` on delete.
    pub data: Option<Value>,
    pub self_link: Option<String>,
    /// The attributes a client needs to drop a deleted record from its caches.
    pub previous: Option<Value>,
    pub city_id: Option<i64>,
    pub country_code: Option<String>,
}

/// `ChangeRecorder::record`. Broadcast and webhook failures are logged, not raised, so a write never
/// fails over its fan-out.
pub async fn record(change: Change, actor: Option<i64>) -> laravel::Result<Option<ApiChange>> {
    let config = laravel::config().section::<ChangeLogConfig>().clone();
    if !config.enabled {
        return Ok(None);
    }

    let occurred_at = crate::php::date::stored_now()?;
    let mut envelope = Map::new();
    envelope.insert("action".into(), change.action.as_str().into());
    envelope.insert("resource".into(), change.resource.into());
    envelope.insert("id".into(), change.id.into());
    envelope.insert("sequence".into(), Value::Null);
    envelope.insert("occurred_at".into(), crate::php::date::iso8601(&occurred_at).into());
    envelope.insert("api_version".into(), config.api_version.clone().into());
    envelope.insert("data".into(), change.data.unwrap_or(Value::Null));
    envelope.insert("links".into(), json!({ "self": change.self_link }));
    if change.action == Action::Deleted {
        envelope.insert("previous".into(), change.previous.unwrap_or_else(|| json!({})));
    }

    let mut row = create!(ApiChange {
        resource: change.resource,
        resource_id: change.id,
        action: change.action.as_str(),
        user_id: actor,
        country_code: change.country_code,
        city_id: change.city_id,
        payload: Value::Object(envelope.clone()),
        occurred_at,
    })
    .await?;

    // The row id is the change's sequence, known only after the insert.
    envelope.insert("sequence".into(), row.id.into());
    let payload = Value::Object(envelope);
    update!(row {
        payload: payload.clone()
    })
    .await?;

    let event = ResourceChanged::new(broadcast_payload(&payload));
    if let Err(error) = event.dispatch().await {
        log_failure(&row, &error, "Broadcast der Aenderung fehlgeschlagen");
    }

    if WEBHOOK_RESOURCES.contains(&change.resource)
        && let Err(error) = schedule_webhooks(&row).await
    {
        log_failure(&row, &error, "Webhook-Zustellung konnte nicht eingeplant werden");
    }

    Ok(Some(row))
}

/// The `meetup-event` row of `ChangeRecorder::RESOURCES`: the event with its tags, named in the
/// requesting client's `locale`.
pub async fn meetup_event(
    event: &MeetupEvent,
    action: Action,
    actor: Option<i64>,
    locale: Option<&str>,
) -> laravel::Result<()> {
    let data = match action {
        Action::Deleted => None,
        Action::Created | Action::Updated => {
            let fresh = MeetupEvent::query()
                .with(MeetupEvent::tags.query(|tags| tags.order_by(Tag::order_column)))
                .filter(MeetupEvent::id.eq(event.id))
                .first()
                .await?;
            let fresh = fresh.as_ref().unwrap_or(event);
            Some(serde_json::to_value(MeetupEventResource::with_tags(fresh, locale))?)
        }
    };

    record(
        Change {
            resource: "meetup-event",
            id: event.id,
            action,
            data,
            self_link: None,
            previous: Some(json!({ "meetup_id": event.meetup_id })),
            city_id: None,
            country_code: None,
        },
        actor,
    )
    .await
    .map(drop)
}

/// The `meetup` row of `ChangeRecorder::RESOURCES`: the meetup with its media.
pub async fn meetup(meetup: &Meetup, action: Action, actor: Option<i64>) -> laravel::Result<()> {
    let data = match action {
        Action::Deleted => None,
        Action::Created | Action::Updated => {
            let fresh = Meetup::query()
                .with(Meetup::logo)
                .filter(Meetup::id.eq(meetup.id))
                .first()
                .await?;
            match fresh {
                Some(fresh) => Some(serde_json::to_value(MeetupResource::new(&fresh).await?)?),
                None => None,
            }
        }
    };

    record(
        Change {
            resource: "meetup",
            id: meetup.id,
            action,
            data,
            self_link: None,
            previous: Some(json!({ "slug": meetup.slug, "city_id": meetup.city_id })),
            city_id: Some(meetup.city_id),
            country_code: None,
        },
        actor,
    )
    .await
    .map(drop)
}

/// `ChangeRecorder::record` for a `City`: no self link, its own id as the city.
pub async fn city(city: &City, action: Action, actor: Option<i64>) -> laravel::Result<()> {
    let data = match action {
        Action::Deleted => None,
        Action::Created | Action::Updated => match City::find(city.id).await? {
            Some(fresh) => Some(serde_json::to_value(CityResource::new(&fresh))?),
            None => None,
        },
    };
    // `countryCode()` reads only a loaded relation: `HasSlug` loads the country while creating
    // the slug, and an update, which keeps the slug, leaves it unloaded.
    let country_code = match action {
        Action::Created => Country::find(city.country_id).await?.map(|country| country.code),
        Action::Updated | Action::Deleted => None,
    };

    record(
        Change {
            resource: "city",
            id: city.id,
            action,
            data,
            self_link: None,
            previous: Some(json!({ "slug": city.slug, "country_id": city.country_id })),
            city_id: Some(city.id),
            country_code,
        },
        actor,
    )
    .await
    .map(drop)
}

fn log_failure(change: &ApiChange, error: &laravel::Error, message: &str) {
    tracing::warn!(
        sequence = change.id,
        resource = %change.resource,
        action = %change.action,
        error = %error,
        "{message}"
    );
}

async fn schedule_webhooks(change: &ApiChange) -> laravel::Result<()> {
    let subscriptions = WebhookSubscription::query()
        .filter(WebhookSubscription::approved_at.is_not_null())
        .filter(WebhookSubscription::active.eq(true))
        .filter(WebhookSubscription::disabled_at.is_null())
        .get()
        .await?;

    for subscription in subscriptions {
        if !subscription
            .resources
            .iter()
            .any(|resource| resource == &change.resource)
        {
            continue;
        }
        let delivery = create!(WebhookDelivery {
            subscription_id: subscription.id,
            api_change_id: Some(change.id),
            payload: change.payload.clone(),
        })
        .await?;
        DeliverWebhook {
            subscription_id: subscription.id,
            delivery_id: delivery.id,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

/// `ChangeRecorder::broadcastPayload`: the payload, or without its data when `json_encode` makes
/// it longer than [`MAX_BROADCAST_BYTES`].
fn broadcast_payload(payload: &Value) -> Value {
    if php_encoded_len(payload) <= MAX_BROADCAST_BYTES {
        return payload.clone();
    }

    let mut truncated = payload.clone();
    if let Value::Object(map) = &mut truncated {
        map.insert("data".into(), Value::Null);
        map.insert("truncated".into(), true.into());
    }
    truncated
}

/// The length of `json_encode($value)` with its default flags, which escape `/` and every
/// character outside ASCII as `\uXXXX`.
fn php_encoded_len(value: &Value) -> usize {
    let compact = value.to_string();
    let escapes: usize = compact
        .chars()
        .map(|c| match c {
            '/' => 1,
            c if !c.is_ascii() => c.len_utf16() * 6 - c.len_utf8(),
            _ => 0,
        })
        .sum();

    compact.len() + escapes
}

/// The PHP app's `ResourceChanged`, published on `portal` (and `meetup-events` for events) under the
/// name `<resource>.<action>`.
#[derive(Event)]
#[event(broadcast)]
pub struct ResourceChanged {
    #[event(skip)]
    name: String,
    #[event(skip)]
    payload: Value,
}

impl ResourceChanged {
    fn new(payload: Value) -> Self {
        let name = format!(
            "{}.{}",
            payload["resource"].as_str().unwrap_or_default(),
            payload["action"].as_str().unwrap_or_default()
        );
        Self { name, payload }
    }
}

impl Broadcast for ResourceChanged {
    fn broadcast_on(&self) -> laravel::Result<Vec<Channel>> {
        let mut channels = vec![Channel::public("portal")?];
        if self.payload["resource"] == "meetup-event" {
            channels.push(Channel::public("meetup-events")?);
        }
        Ok(channels)
    }

    fn broadcast_as(&self) -> &str {
        &self.name
    }

    fn broadcast_with(&self) -> laravel::Result<Value> {
        Ok(self.payload.clone())
    }
}

/// The `lecturer` row of `ChangeRecorder::RESOURCES`: the lecturer with its media, linked to
/// `api.lecturers.show`.
pub async fn lecturer(lecturer: &Lecturer, action: Action, actor: Option<i64>) -> laravel::Result<()> {
    let data = match action {
        Action::Deleted => None,
        Action::Created | Action::Updated => {
            let fresh = Lecturer::query()
                .with(Lecturer::media)
                .filter(Lecturer::id.eq(lecturer.id))
                .first()
                .await?;
            match fresh {
                Some(fresh) => Some(serde_json::to_value(LecturerResource::new(&fresh).await?)?),
                None => None,
            }
        }
    };

    record(
        Change {
            resource: "lecturer",
            id: lecturer.id,
            action,
            data,
            self_link: Some(crate::http::url::to(&format!("api/lecturers/{}", lecturer.id))),
            previous: Some(json!({ "slug": lecturer.slug })),
            city_id: None,
            country_code: None,
        },
        actor,
    )
    .await
    .map(drop)
}

/// The `course` row of `ChangeRecorder::RESOURCES`: the course with its media, linked to
/// `api.courses.show`.
pub async fn course(course: &Course, action: Action, actor: Option<i64>) -> laravel::Result<()> {
    let data = match action {
        Action::Deleted => None,
        Action::Created | Action::Updated => {
            let fresh = Course::query()
                .with(Course::media)
                .filter(Course::id.eq(course.id))
                .first()
                .await?;
            match fresh {
                Some(fresh) => Some(serde_json::to_value(CourseResource::new(&fresh).await?)?),
                None => None,
            }
        }
    };

    record(
        Change {
            resource: "course",
            id: course.id,
            action,
            data,
            self_link: Some(crate::http::url::to(&format!("api/courses/{}", course.id))),
            previous: Some(json!({ "lecturer_id": course.lecturer_id })),
            city_id: None,
            country_code: None,
        },
        actor,
    )
    .await
    .map(drop)
}

/// The `course-event` row of `ChangeRecorder::RESOURCES`: the event with its tags, course and
/// city; the city's country stays unloaded, so no country code.
pub async fn course_event(event: &CourseEvent, action: Action, actor: Option<i64>) -> laravel::Result<()> {
    let data = match action {
        Action::Deleted => None,
        Action::Created | Action::Updated => {
            let fresh = CourseEvent::query()
                .with(CourseEvent::tags.query(|tags| tags.order_by(Tag::order_column)))
                .with((CourseEvent::course, CourseEvent::city))
                .filter(CourseEvent::id.eq(event.id))
                .first()
                .await?;
            match fresh {
                Some(fresh) => Some(serde_json::to_value(CourseEventResource::with_tags(&fresh, None))?),
                None => None,
            }
        }
    };

    record(
        Change {
            resource: "course-event",
            id: event.id,
            action,
            data,
            self_link: None,
            previous: Some(json!({ "course_id": event.course_id, "city_id": event.city_id })),
            city_id: event.city_id,
            country_code: None,
        },
        actor,
    )
    .await
    .map(drop)
}
