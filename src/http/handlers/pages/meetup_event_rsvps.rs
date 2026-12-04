//! `meetups.landingpage-event`'s `attend()`, `mightAttend()` and `cannotCome()`: anyone, signed
//! in or not, answers for themselves under the name they type. An account answers as `id_<id>`,
//! a guest as `anon_<session id>`, so a guest's answer lasts as long as their session.

use laravel::prelude::*;
use serde_json::Value;

use crate::changes::Action;
use crate::http::handlers::meetup_events::recalculate_meetup;
use crate::http::pages::Visit;
use crate::http::requests::input;
use crate::models::{Meetup, MeetupEvent, MeetupEventRsvpTime};
use crate::php::validate::{Rule, Validator};

/// The three buttons post one `answer`: `yes`, `maybe` or `no`. Livewire re-rendered the page in
/// place, so every outcome goes back to the page the visitor answered on.
pub async fn store(meetup_event: MeetupEvent, request: Request) -> laravel::Result<Redirect> {
    let visit = Visit::of(&request).await?;
    let input = input(&request);
    let mut validator = Validator::new(&input);
    validator
        .check("answer", &[Rule::Required, Rule::In(&["yes", "maybe", "no"])])
        .await?;
    validator.finish()?;

    let actor = visit.user.as_ref().map(|user| user.id);
    // `getUserIdentifier()`, closed with the separator so `id_1` does not match `id_12|…`.
    let prefix = match &visit.user {
        Some(user) => format!("id_{}|", user.id),
        None => format!("anon_{}|", request.session()?.id()),
    };
    let mut event = meetup_event;

    let answer = input["answer"].as_str().unwrap_or_default();
    if answer == "no" {
        remove_answer(&mut event, &prefix, actor).await?;
        return Ok(Redirect::back());
    }

    // A meetup that switched sign-ups off ignores both answers without a word.
    if !Meetup::find_or_fail(event.meetup_id).await?.rsvp_enabled {
        return Ok(Redirect::back());
    }
    let mut validator = Validator::new(&input);
    validator
        .check("name", &[Rule::Required, Rule::String, Rule::Min(2)])
        .await?;
    validator.finish()?;

    remove_answer(&mut event, &prefix, actor).await?;
    let entry = format!("{prefix}{}", input["name"].as_str().unwrap_or_default());
    let (attendees, might_attendees) = match answer {
        "yes" => (MeetupEvent::list_with(&event.attendees, &entry), None),
        _ => (None, MeetupEvent::list_with(&event.might_attendees, &entry)),
    };
    save_lists(&mut event, attendees, might_attendees, actor).await?;

    Ok(Redirect::back())
}

/// `removeFromLists()`: the visitor's entries leave both lists. A signed-in visitor's answer is
/// stamped, so it can outrank an older Nostr RSVP of the same person.
async fn remove_answer(event: &mut MeetupEvent, prefix: &str, actor: Option<i64>) -> laravel::Result<()> {
    let (attendees, might_attendees) = event.lists_without(prefix);
    save_lists(event, attendees, might_attendees, actor).await?;
    if let Some(user_id) = actor {
        MeetupEventRsvpTime::record(event.id, user_id).await?;
    }

    Ok(())
}

/// `$this->event->update([...])` with the lists that changed. As in the PHP app, every save
/// recalculates the meetup's activity (`MeetupEventObserver::saved`), and one that wrote
/// something is recorded (`ApiChangeObserver::updated`).
async fn save_lists(
    event: &mut MeetupEvent,
    attendees: Option<Value>,
    might_attendees: Option<Value>,
    actor: Option<i64>,
) -> laravel::Result<()> {
    if attendees.is_some() || might_attendees.is_some() {
        let mut update = event.update();
        if let Some(attendees) = attendees {
            update = update.attendees(Some(attendees));
        }
        if let Some(might_attendees) = might_attendees {
            update = update.might_attendees(Some(might_attendees));
        }
        update.await?;
        crate::changes::meetup_event(event, Action::Updated, actor, None).await?;
    }

    recalculate_meetup(event.meetup_id, actor).await
}
