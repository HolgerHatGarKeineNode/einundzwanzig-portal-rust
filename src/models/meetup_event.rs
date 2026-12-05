use laravel::Enum;
use laravel::auth::policy;
use laravel::model::{BelongsTo, Changes, Draft, Faker, Hooks, IntoCreate, MorphToMany, create, factory, model};
use laravel::numeric::Decimal;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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

/// The PHP app's `App\Enums\RsvpStatus`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RsvpStatus {
    Attending,
    Maybe,
    None,
}

#[model(morph = "App\\Models\\MeetupEvent", hooks)]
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

/// The PHP app's saving listeners: `NormalizesText`, the links hook, and the calendar sequence.
impl Hooks for MeetupEvent {
    /// A create that sets `links` normalises them and takes `link` from the first; one that sets
    /// only `link`, even to null, makes it the only entry.
    async fn creating(event: &mut Draft<Self>) -> laravel::Result<()> {
        for column in [MeetupEvent::title, MeetupEvent::location] {
            if let Some(Some(text)) = event.get(column) {
                let clean = crate::php::label(text);
                event.set(column, (!clean.is_empty()).then_some(clean));
            }
        }
        if let Some(Some(text)) = event.get(MeetupEvent::description) {
            let clean = crate::php::trim(text).to_owned();
            event.set(MeetupEvent::description, (!clean.is_empty()).then_some(clean));
        }

        let links = match (event.get(MeetupEvent::links), event.get(MeetupEvent::link)) {
            (Some(Some(links)), _) => Some(normalise_links(links)),
            (_, Some(link)) => Some(with_first_link(&Value::Null, link.as_deref())),
            _ => None,
        };
        if let Some(links) = links {
            event.set(MeetupEvent::link, first_url(&links));
            event.set(MeetupEvent::links, Some(links));
        }

        Ok(())
    }

    /// The same on update, where `links: null` keeps the stored links, plus: a change of
    /// `cancelled_at` between set and unset is a new calendar revision.
    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        self.title = normalised_label(self.title.take());
        self.location = normalised_label(self.location.take());
        self.description = self
            .description
            .take()
            .map(|text| crate::php::trim(&text).to_owned())
            .filter(|text| !text.is_empty());

        let mut links_changed = changes.has(MeetupEvent::links);
        if links_changed && self.links.is_none() {
            self.links = changes.old(MeetupEvent::links).clone();
            links_changed = false;
        }
        if links_changed {
            let links = normalise_links(self.links.as_ref().unwrap_or(&Value::Null));
            self.link = first_url(&links);
            self.links = Some(links);
        } else if changes.has(MeetupEvent::link) {
            let links = with_first_link(self.links.as_ref().unwrap_or(&Value::Null), self.link.as_deref());
            self.link = first_url(&links);
            self.links = Some(links);
        }

        if changes.has(MeetupEvent::cancelled_at)
            && changes.old(MeetupEvent::cancelled_at).is_some() != self.cancelled_at.is_some()
        {
            self.calendar_sequence_offset += 1;
        }

        Ok(())
    }
}

fn normalised_label(text: Option<String>) -> Option<String> {
    text.map(|text| crate::php::label(&text))
        .filter(|text| !text.is_empty())
}

/// `MeetupEvent::normaliseLinks`: each entry as `{"url"}` or `{"url", "label"}`, trimmed, without
/// the entries whose URL is blank.
pub fn normalise_links(links: &Value) -> Value {
    let entries: Vec<&Value> = match links {
        Value::Array(list) => list.iter().collect(),
        Value::Object(map) => map.values().collect(),
        _ => Vec::new(),
    };

    entries
        .into_iter()
        .filter_map(|entry| {
            let (url, label) = match entry {
                Value::Object(entry) => (php_string(entry.get("url")), php_string(entry.get("label"))),
                scalar => (php_string(Some(scalar)), String::new()),
            };
            let (url, label) = (crate::php::trim(&url), crate::php::trim(&label));

            match (url.is_empty(), label.is_empty()) {
                (true, _) => None,
                (false, true) => Some(json!({ "url": url })),
                (false, false) => Some(json!({ "url": url, "label": label })),
            }
        })
        .collect()
}

/// `MeetupEvent::withFirstLink`: the links with the first entry replaced by `url`, or dropped
/// when `url` is blank.
pub fn with_first_link(links: &Value, url: Option<&str>) -> Value {
    let mut entries = match normalise_links(links) {
        Value::Array(entries) => entries,
        _ => Vec::new(),
    };
    let replacement = match normalise_links(&json!([url])) {
        Value::Array(entries) => entries,
        _ => Vec::new(),
    };
    let first = entries.len().min(1);
    entries.splice(0..first, replacement);

    Value::Array(entries)
}

fn first_url(links: &Value) -> Option<String> {
    links.get(0)?.get("url")?.as_str().map(str::to_owned)
}

impl MeetupEvent {
    /// `MeetupEvent::MAX_LINKS`.
    pub const MAX_LINKS: i64 = 5;

    /// The event's own title as the PHP views test it (`$event->title ?: …`): `"0"` and `""` are none.
    pub fn own_title(&self) -> Option<&str> {
        crate::php::truthy(self.title.as_deref())
    }

    /// `displayTitle()`: the event's own title, else its meetup's name.
    pub fn display_title<'a>(&'a self, meetup: &'a Meetup) -> &'a str {
        self.own_title().unwrap_or(&meetup.name)
    }

    /// `rsvpPrefixFor`: a signed-in user's entries start with `id_<id>|`.
    fn rsvp_prefix(user: &User) -> String {
        format!("id_{}|", user.id)
    }

    /// `rsvpStatusFor`.
    pub fn rsvp_status_for(&self, user: &User) -> RsvpStatus {
        let prefix = Self::rsvp_prefix(user);
        let holds = |list: &Option<Value>| {
            list_values(list)
                .iter()
                .any(|entry| php_string(Some(entry)).starts_with(&prefix))
        };

        if holds(&self.attendees) {
            RsvpStatus::Attending
        } else if holds(&self.might_attendees) {
            RsvpStatus::Maybe
        } else {
            RsvpStatus::None
        }
    }

    /// `setRsvpFor`'s new `attendees` and `might_attendees`: the user's entry removed from both,
    /// then added to the list `status` names.
    pub fn rsvp_lists(&self, user: &User, status: RsvpStatus) -> (Value, Value) {
        let prefix = Self::rsvp_prefix(user);
        let without = |list: &Option<Value>| -> Vec<Value> {
            list_values(list)
                .into_iter()
                .filter(|entry| !php_string(Some(entry)).starts_with(&prefix))
                .collect()
        };
        let (mut attendees, mut might_attendees) = (without(&self.attendees), without(&self.might_attendees));
        let entry = Value::String(format!("{prefix}{}", user.name));
        match status {
            RsvpStatus::Attending => attendees.push(entry),
            RsvpStatus::Maybe => might_attendees.push(entry),
            RsvpStatus::None => {}
        }

        (attendees.into(), might_attendees.into())
    }

    /// The landing page's `removeFromLists()`: both lists without the entries that start with
    /// `prefix`, their keys kept as Laravel's `reject()` keeps them. A list comes back only when
    /// Eloquent would see it dirty, so an unchanged one is neither written nor recorded.
    pub fn lists_without(&self, prefix: &str) -> (Option<Value>, Option<Value>) {
        let without = |list: &Option<Value>| {
            let mut entries = PhpArray::decode(list.as_ref());
            entries
                .0
                .retain(|(_, entry)| !php_string(Some(entry)).starts_with(prefix));
            entries.dirty_against(list.as_ref())
        };

        (without(&self.attendees), without(&self.might_attendees))
    }

    /// The landing page's `attend()` and `mightAttend()`: `list` with `entry` pushed unless it
    /// holds it already; `None` when nothing changes.
    pub fn list_with(list: &Option<Value>, entry: &str) -> Option<Value> {
        let mut entries = PhpArray::decode(list.as_ref());
        if !entries.0.iter().any(|(_, held)| held.as_str() == Some(entry)) {
            entries.push(Value::String(entry.to_owned()));
        }

        entries.dirty_against(list.as_ref())
    }

    /// The attendees' display names, without their `id_<id>|` prefix.
    pub fn attendee_names(&self) -> Vec<String> {
        list_values(&self.attendees)
            .iter()
            .map(|entry| {
                let entry = php_string(Some(entry));
                entry.split_once('|').map_or(entry.clone(), |(_, name)| name.to_owned())
            })
            .collect()
    }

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

/// A PHP array as the `array` cast decodes a JSON column: keys in order, a list keyed `0..n`.
#[derive(PartialEq)]
struct PhpArray(Vec<(PhpKey, Value)>);

#[derive(Clone, PartialEq)]
enum PhpKey {
    Int(i64),
    Text(String),
}

impl PhpArray {
    /// `collect($this->attendees ?? [])`; the column is `json`, so object keys keep PHP's order.
    fn decode(value: Option<&Value>) -> Self {
        let entries: Vec<(PhpKey, Value)> = match value {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(list)) => list
                .iter()
                .enumerate()
                .map(|(index, entry)| (PhpKey::Int(index as i64), entry.clone()))
                .collect(),
            Some(Value::Object(map)) => map
                .iter()
                .map(|(key, entry)| (PhpKey::of(key), entry.clone()))
                .collect(),
            Some(scalar) => vec![(PhpKey::Int(0), scalar.clone())],
        };
        Self(entries)
    }

    /// `$items[] = $value`: the next key after the largest integer key.
    fn push(&mut self, value: Value) {
        let next = self
            .0
            .iter()
            .filter_map(|(key, _)| match key {
                PhpKey::Int(index) => Some(index + 1),
                PhpKey::Text(_) => None,
            })
            .max()
            .unwrap_or(0)
            .max(0);
        self.0.push((PhpKey::Int(next), value));
    }

    /// `json_encode`: a list when the keys are `0..n` in order, else an object.
    fn encode(&self) -> Value {
        let is_list = self
            .0
            .iter()
            .enumerate()
            .all(|(index, (key, _))| *key == PhpKey::Int(index as i64));
        if is_list {
            return Value::Array(self.0.iter().map(|(_, entry)| entry.clone()).collect());
        }

        Value::Object(
            self.0
                .iter()
                .map(|(key, entry)| {
                    let key = match key {
                        PhpKey::Int(index) => index.to_string(),
                        PhpKey::Text(text) => text.clone(),
                    };
                    (key, entry.clone())
                })
                .collect(),
        )
    }

    /// The encoded array when Eloquent's `originalIsEquivalent` would call the column dirty: the
    /// decoded values differ, and a `NULL` column differs from any array.
    fn dirty_against(&self, stored: Option<&Value>) -> Option<Value> {
        let unchanged = stored.is_some_and(|stored| !stored.is_null() && Self::decode(Some(stored)) == *self);

        (!unchanged).then(|| self.encode())
    }
}

impl PhpKey {
    /// PHP turns a decimal integer string key into an integer key.
    fn of(key: &str) -> Self {
        match key.parse::<i64>() {
            Ok(index) if index.to_string() == key => Self::Int(index),
            _ => Self::Text(key.to_owned()),
        }
    }
}

/// One entry of [`MeetupEvent::link_list`].
#[derive(Serialize)]
pub struct EventLink {
    pub url: String,
    pub label: Option<String>,
}

/// An RSVP list's entries, which PHP reads alike whether the JSON holds a list or an object.
fn list_values(list: &Option<Value>) -> Vec<Value> {
    match list {
        Some(Value::Array(values)) => values.clone(),
        Some(Value::Object(map)) => map.values().cloned().collect(),
        _ => Vec::new(),
    }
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
