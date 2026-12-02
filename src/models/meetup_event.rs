use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::{Timestamp, ToSpan};

use crate::models::Meetup;

#[model]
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
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub meetup: BelongsTo<Meetup>,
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

    /// The event id from a status like `Sent event <id> to <relays>`, as PHP's
    /// `str($status)->after('Sent event ')->before(' to ')` cuts it.
    pub fn nostr_note(&self) -> &str {
        let status = self.nostr_status.as_deref().unwrap_or_default();
        let after = status.split_once("Sent event ").map_or(status, |(_, rest)| rest);

        after.split_once(" to ").map_or(after, |(note, _)| note)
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
