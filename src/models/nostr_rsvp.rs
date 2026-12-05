//! Hybrid RSVP (D12, D12a): the Nostr answers `nostr:ingest-rsvps` stores apart from the attendee
//! lists, and when a signed-in user last answered through the portal.

use laravel::Enum;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model, row};
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::{MeetupEvent, RsvpStatus, User};

/// The PHP app's `App\Enums\NostrRsvpStatus`: the `status` tag of a kind 31925 as it is on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum NostrRsvpStatus {
    Accepted,
    Tentative,
    Declined,
}

impl NostrRsvpStatus {
    pub fn from_tag(value: &str) -> Option<Self> {
        match value {
            "accepted" => Some(Self::Accepted),
            "tentative" => Some(Self::Tentative),
            "declined" => Some(Self::Declined),
            _ => None,
        }
    }

    /// What the answer means on the portal's lists: `declined` puts the person on neither.
    pub fn to_rsvp_status(self) -> RsvpStatus {
        match self {
            Self::Accepted => RsvpStatus::Attending,
            Self::Tentative => RsvpStatus::Maybe,
            Self::Declined => RsvpStatus::None,
        }
    }
}

/// The newest valid kind 31925 of one key for one meetup event; written only by the ingest.
#[model(table = "meetup_event_nostr_rsvps")]
pub struct MeetupEventNostrRsvp {
    pub id: i64,
    pub meetup_event_id: i64,
    pub pubkey: String,
    pub nostr_event_id: String,
    pub d_tag: String,
    pub status: NostrRsvpStatus,
    pub rsvp_created_at: i64,
    /// The account whose `users.nostr` is this key's npub.
    pub user_id: Option<i64>,
    pub created_at: Option<Timestamp>,
    /// When the portal stored this answer; it moves only when a newer RSVP replaces it.
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub meetup_event: BelongsTo<MeetupEvent>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

/// When a signed-in user last answered an event through the portal, so the newer of a portal
/// and a Nostr answer can win. A missing row means the account never answered in the portal.
#[model(table = "meetup_event_rsvp_times")]
pub struct MeetupEventRsvpTime {
    pub id: i64,
    pub meetup_event_id: i64,
    pub user_id: i64,
    pub answered_at: Timestamp,
}

impl MeetupEventRsvpTime {
    /// `MeetupEventRsvpTime::record`: stamp "this user answered this event now", next to every
    /// portal answer including a withdrawal. An upsert, so two concurrent answers keep one row.
    pub async fn record(meetup_event_id: i64, user_id: i64) -> laravel::Result<()> {
        Self::upsert(
            [row!(MeetupEventRsvpTime {
                meetup_event_id,
                user_id,
                answered_at: crate::php::date::stored_now()?,
            })],
            [Self::meetup_event_id, Self::user_id],
            [Self::answered_at],
        )
        .await?;

        Ok(())
    }
}

/// Rows as the ingest would have stored them; the hex values are random, not signed, because
/// nothing reading the table verifies a stored row again.
#[factory(MeetupEventNostrRsvp)]
pub struct MeetupEventNostrRsvpFactory;

impl MeetupEventNostrRsvpFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<MeetupEventNostrRsvp> {
        create!(MeetupEventNostrRsvp {
            meetup_event: MeetupEvent::factory(),
            pubkey: random_hex(fake),
            nostr_event_id: random_hex(fake),
            d_tag: fake.uuid().to_string(),
            status: NostrRsvpStatus::Accepted,
            rsvp_created_at: (laravel::now() - 1.hour()).timestamp().as_second(),
        })
    }

    pub fn tentative(self) -> Self {
        self.state(|rsvp, _| rsvp.status(NostrRsvpStatus::Tentative))
    }

    pub fn declined(self) -> Self {
        self.state(|rsvp, _| rsvp.status(NostrRsvpStatus::Declined))
    }
}

/// 32 random bytes as hex, the shape of a pubkey or an event id.
fn random_hex(fake: &mut Faker) -> String {
    format!("{}{}", fake.uuid(), fake.uuid()).replace('-', "")
}
