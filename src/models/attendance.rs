//! `MeetupEventAttendance`: who attends a meetup event once Nostr RSVPs count (D12a), merged when
//! read and never written back into the attendee JSON.
//!
//! A Nostr RSVP of a key linked to an account is that user's answer, and of a user's portal and
//! Nostr answer the newer one wins. An RSVP of an unlinked key is only counted ("+N via Nostr"),
//! never loaded: those are the rows a stranger can multiply at will.

use std::collections::HashMap;

use laravel::db::{self, col};
use serde_json::Value;

use super::meetup_event::list_values;
use crate::models::{
    MeetupEvent, MeetupEventNostrRsvp, MeetupEventRsvpTime, NostrRsvpStatus, RsvpStatus, display_name,
};
use crate::php::cast;

/// The four numbers a list shows of an event, detached from the event they were counted for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttendanceCounts {
    pub attendees: usize,
    pub might_attendees: usize,
    pub nostr_attendees: usize,
    pub nostr_might_attendees: usize,
}

impl AttendanceCounts {
    /// The counts of every event by id, in the three queries of [`Attendance::of_all`].
    pub async fn by_event(events: &[&MeetupEvent]) -> laravel::Result<HashMap<i64, Self>> {
        Ok(Attendance::of_all(events)
            .await?
            .iter()
            .map(|attendance| (attendance.event.id, attendance.counts()))
            .collect())
    }
}

pub struct Attendance<'a> {
    event: &'a MeetupEvent,
    /// The answer a newer linked Nostr RSVP gives for a user.
    overrides: HashMap<i64, RsvpStatus>,
    /// The linked RSVPs in stored order: the user and the account's current name.
    linked: Vec<(i64, String)>,
    nostr_attendees: usize,
    nostr_might_attendees: usize,
}

impl<'a> Attendance<'a> {
    pub async fn of(event: &'a MeetupEvent) -> laravel::Result<Self> {
        let mut all = Self::of_all(&[event]).await?;

        Ok(all.remove(0))
    }

    /// The attendance of every event, in the given order, in three queries however many events
    /// and RSVPs there are; the third runs only when one of them has a linked RSVP.
    pub async fn of_all(events: &[&'a MeetupEvent]) -> laravel::Result<Vec<Self>> {
        let ids: Vec<i64> = events.iter().map(|event| event.id).collect();
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let counts: Vec<(i64, String, i64)> = db::table("meetup_event_nostr_rsvps")
            .select((col("meetup_event_id"), col("status"), col("*").count()))
            .filter(col("meetup_event_id").is_in(&ids) & col("user_id").is_null())
            .group_by(["meetup_event_id", "status"])
            .get()
            .await?;
        let linked = MeetupEventNostrRsvp::query()
            .with(MeetupEventNostrRsvp::user)
            .filter(MeetupEventNostrRsvp::meetup_event_id.is_in(ids.iter().copied()))
            .filter(MeetupEventNostrRsvp::user_id.is_not_null())
            .order_by(MeetupEventNostrRsvp::id)
            .get()
            .await?;
        let answered_at: HashMap<(i64, i64), i64> = if linked.is_empty() {
            HashMap::new()
        } else {
            MeetupEventRsvpTime::query()
                .filter(MeetupEventRsvpTime::meetup_event_id.is_in(linked.iter().map(|rsvp| rsvp.meetup_event_id)))
                .get()
                .await?
                .into_iter()
                .map(|time| ((time.meetup_event_id, time.user_id), time.answered_at.as_second()))
                .collect()
        };

        Ok(events
            .iter()
            .map(|event| {
                let count = |status: NostrRsvpStatus| {
                    counts
                        .iter()
                        .filter(|(id, stored, _)| *id == event.id && NostrRsvpStatus::from_tag(stored) == Some(status))
                        .map(|(_, _, count)| usize::try_from(*count).unwrap_or(0))
                        .sum()
                };
                let mut attendance = Self {
                    event,
                    overrides: HashMap::new(),
                    linked: Vec::new(),
                    nostr_attendees: count(NostrRsvpStatus::Accepted),
                    nostr_might_attendees: count(NostrRsvpStatus::Tentative),
                };
                let on_portal_list: Vec<i64> = [&event.attendees, &event.might_attendees]
                    .into_iter()
                    .flat_map(list_values)
                    .filter_map(|entry| user_id_of(&cast::display_string(&entry)))
                    .collect();
                for rsvp in linked.iter().filter(|rsvp| rsvp.meetup_event_id == event.id) {
                    let Some(user_id) = rsvp.user_id else { continue };
                    attendance.linked.push((
                        user_id,
                        rsvp.user.as_ref().map(|user| user.name.clone()).unwrap_or_default(),
                    ));
                    // An answer of unknown age on the list is not beaten by a Nostr answer, and
                    // the portal wins an exact tie.
                    match answered_at.get(&(event.id, user_id)) {
                        None if on_portal_list.contains(&user_id) => continue,
                        Some(portal) if *portal >= nostr_answered_at(rsvp) => continue,
                        _ => {}
                    }
                    attendance.overrides.insert(user_id, rsvp.status.to_rsvp_status());
                }

                attendance
            })
            .collect())
    }

    /// `statusFor`: the newer linked Nostr answer, else the portal lists.
    pub fn status_for(&self, user_id: i64) -> RsvpStatus {
        if let Some(status) = self.overrides.get(&user_id) {
            return *status;
        }
        let holds = |list: &Option<Value>| {
            self.portal_entries(list)
                .iter()
                .any(|entry| user_id_of(&cast::display_string(entry)) == Some(user_id))
        };
        if holds(&self.event.attendees) {
            RsvpStatus::Attending
        } else if holds(&self.event.might_attendees) {
            RsvpStatus::Maybe
        } else {
            RsvpStatus::None
        }
    }

    pub fn attendees_count(&self) -> usize {
        self.count(&self.event.attendees, RsvpStatus::Attending)
    }

    pub fn might_attendees_count(&self) -> usize {
        self.count(&self.event.might_attendees, RsvpStatus::Maybe)
    }

    /// The attending list in the stored `id_<user>|<name>` form, linked Nostr answers merged in
    /// under the account's current name.
    pub fn attendee_entries(&self) -> Vec<Value> {
        self.entries(&self.event.attendees, RsvpStatus::Attending)
    }

    pub fn might_attendee_entries(&self) -> Vec<Value> {
        self.entries(&self.event.might_attendees, RsvpStatus::Maybe)
    }

    /// The attendees' names without their `id_<id>|` prefix, as [`display_name`]s: one holding
    /// an e-mail address reads `anonymous`.
    pub fn attendee_names(&self, anonymous: &str) -> Vec<String> {
        self.attendee_entries()
            .iter()
            .map(|entry| {
                let entry = cast::display_string(entry);
                let name = entry.split_once('|').map_or(entry.as_str(), |(_, name)| name);
                display_name(name).unwrap_or_else(|| anonymous.to_owned())
            })
            .collect()
    }

    pub fn counts(&self) -> AttendanceCounts {
        AttendanceCounts {
            attendees: self.attendees_count(),
            might_attendees: self.might_attendees_count(),
            nostr_attendees: self.nostr_attendees,
            nostr_might_attendees: self.nostr_might_attendees,
        }
    }

    /// Accepted Nostr RSVPs of keys linked to no account.
    pub fn nostr_attendees(&self) -> usize {
        self.nostr_attendees
    }

    /// Tentative Nostr RSVPs of keys linked to no account.
    pub fn nostr_might_attendees(&self) -> usize {
        self.nostr_might_attendees
    }

    fn count(&self, stored: &Option<Value>, status: RsvpStatus) -> usize {
        let overridden = self.overrides.values().filter(|answer| **answer == status).count();

        self.portal_entries(stored).len() + overridden
    }

    fn entries(&self, stored: &Option<Value>, status: RsvpStatus) -> Vec<Value> {
        let mut entries = self.portal_entries(stored);
        for (user_id, name) in &self.linked {
            if self.overrides.get(user_id) == Some(&status) {
                entries.push(Value::String(format!("id_{user_id}|{name}")));
            }
        }

        entries
    }

    /// The stored entries without those of users whose newer answer came from Nostr.
    fn portal_entries(&self, stored: &Option<Value>) -> Vec<Value> {
        list_values(stored)
            .into_iter()
            .filter(|entry| {
                user_id_of(&cast::display_string(entry)).is_none_or(|user| !self.overrides.contains_key(&user))
            })
            .collect()
    }
}

/// When a Nostr answer counts as given: its `created_at`, but never later than the moment the
/// portal stored it, so a fast clock cannot make a later portal answer lose.
fn nostr_answered_at(rsvp: &MeetupEventNostrRsvp) -> i64 {
    match rsvp.updated_at {
        Some(stored_at) => rsvp.rsvp_created_at.min(stored_at.as_second()),
        None => rsvp.rsvp_created_at,
    }
}

/// `userIdOf`: the user of an `id_<user>|<name>` entry, none for a guest's `anon_…`. PHP's `(int)`
/// saturates an overlong number.
fn user_id_of(entry: &str) -> Option<i64> {
    let (digits, _) = entry.strip_prefix("id_")?.split_once('|')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    Some(digits.parse().unwrap_or(i64::MAX))
}
