use laravel::Enum;
use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, MorphToMany, create, factory, model};
use laravel::numeric::Decimal;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::{Meetup, Tag, Tagging, User};

/// The PHP app's `App\Enums\RecurrenceType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RecurrenceType {
    Daily,
    Weekly,
    Monthly,
    Yearly,
    Custom,
}

#[model(morph = "App\\Models\\MeetupEvent")]
pub struct MeetupEvent {
    pub id: i64,
    pub meetup_id: i64,
    pub title: Option<String>,
    pub start: Timestamp,
    pub end: Option<Timestamp>,
    pub cancelled_at: Option<Timestamp>,
    pub location: Option<String>,
    pub description: Option<String>,
    pub link: Option<String>,
    pub osm_type: Option<String>,
    pub osm_id: Option<i64>,
    pub osm_name: Option<String>,
    pub osm_address: Option<String>,
    pub osm_lat: Option<Decimal>,
    pub osm_lon: Option<Decimal>,
    /// The event's links: a list of URLs or of `{"url": ...}` objects.
    pub links: Option<serde_json::Value>,
    /// RSVP entries; mostly lists, though some old rows hold JSON objects.
    pub attendees: Option<serde_json::Value>,
    pub might_attendees: Option<serde_json::Value>,
    pub nostr_status: Option<String>,
    pub nostr_coordinate: Option<String>,
    pub nostr_payload_hash: Option<String>,
    #[default]
    pub nostr_publish_attempts: i16,
    pub nostr_publish_failed_hash: Option<String>,
    pub recurrence_type: Option<RecurrenceType>,
    pub recurrence_day_of_week: Option<String>,
    pub recurrence_day_position: Option<String>,
    #[default]
    pub recurrence_interval: Option<i32>,
    /// When a recurring series stops producing occurrences; [`MeetupEvent::end`] ends this one.
    pub recurrence_end_date: Option<Timestamp>,
    pub recurrence_group: Option<Uuid>,
    /// How often the organiser changed the event's calendar status, added to the ICS `SEQUENCE`.
    #[default]
    pub calendar_sequence_offset: i32,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[belongs_to]
    pub meetup: BelongsTo<Meetup>,
    #[morph_to_many(Tagging::taggable)]
    pub tags: MorphToMany<Tag>,
}

impl MeetupEvent {
    /// PHP's `count($attendees ?? [])`, which counts the keys of an object as well.
    pub fn count_of(entries: Option<&serde_json::Value>) -> usize {
        match entries {
            Some(serde_json::Value::Array(list)) => list.len(),
            Some(serde_json::Value::Object(map)) => map.len(),
            _ => 0,
        }
    }

    /// The PHP app's `linkList()`: `links`, or the single `link` before there were several, each
    /// entry trimmed and without the ones whose URL is blank.
    pub fn link_list(&self) -> Vec<EventLink> {
        let single;
        let entries: &[serde_json::Value] = match (&self.links, &self.link) {
            (Some(serde_json::Value::Array(links)), _) => links,
            (Some(links), _) if !links.is_null() => &[],
            (_, Some(link)) => {
                single = [serde_json::Value::String(link.clone())];
                &single
            }
            _ => &[],
        };

        entries
            .iter()
            .filter_map(|entry| {
                let (url, label) = match entry {
                    serde_json::Value::Object(entry) => (php_string(entry.get("url")), php_string(entry.get("label"))),
                    serde_json::Value::Array(_) => (String::new(), String::new()),
                    scalar => (php_string(Some(scalar)), String::new()),
                };
                let (url, label) = (crate::php::trim(&url), crate::php::trim(&label));

                (!url.is_empty()).then(|| EventLink {
                    url: url.to_owned(),
                    label: (!label.is_empty()).then(|| label.to_owned()),
                })
            })
            .collect()
    }

    /// The event id from a status like `Sent event <id> to <relays>`, as PHP's
    /// `str($status)->after('Sent event ')->before(' to ')` cuts it.
    pub fn nostr_note(&self) -> &str {
        let status = self.nostr_status.as_deref().unwrap_or_default();
        let after = status.split_once("Sent event ").map_or(status, |(_, rest)| rest);

        after.split_once(" to ").map_or(after, |(note, _)| note)
    }
}

/// One entry of [`MeetupEvent::link_list`].
#[derive(Serialize)]
pub struct EventLink {
    pub url: String,
    pub label: Option<String>,
}

/// PHP's `(string)` of a scalar JSON value; `null` and a missing key are blank.
fn php_string(value: Option<&serde_json::Value>) -> String {
    match value {
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(serde_json::Value::Number(number)) => number.to_string(),
        Some(serde_json::Value::Bool(true)) => "1".to_owned(),
        _ => String::new(),
    }
}

/// The creator, a super admin, or a leader of the event's meetup.
pub struct MeetupEventPolicy;

#[policy]
impl MeetupEventPolicy {
    pub fn view_any(_: &User) -> bool {
        true
    }

    pub async fn view(user: &User, event: &MeetupEvent) -> laravel::Result<bool> {
        user.owns(event.created_by).await
    }

    pub fn create(_: &User) -> bool {
        true
    }

    pub async fn update(user: &User, event: &MeetupEvent) -> laravel::Result<bool> {
        Self::edits(user, event).await
    }

    pub async fn delete(user: &User, event: &MeetupEvent) -> laravel::Result<bool> {
        Self::edits(user, event).await
    }
}

impl MeetupEventPolicy {
    async fn edits(user: &User, event: &MeetupEvent) -> laravel::Result<bool> {
        if user.owns(event.created_by).await? {
            return Ok(true);
        }

        match event.meetup().first().await? {
            Some(meetup) => meetup.is_leader(user).await,
            None => Ok(false),
        }
    }
}

#[factory(MeetupEvent)]
pub struct MeetupEventFactory;

impl MeetupEventFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<MeetupEvent> {
        create!(MeetupEvent {
            meetup: Meetup::factory(),
            start: fake.future(30.days()),
        })
    }
}
