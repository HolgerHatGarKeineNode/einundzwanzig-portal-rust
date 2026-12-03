//! `meetup-privacy-hint-banner`: the one-time note to meetup leaders about the per-meetup RSVP and
//! visibility settings. The PHP layout shows it above every signed-in page.

use laravel::prelude::*;

use crate::models::{Meetup, User};

/// `mount()`: a leader of at least one meetup who has not dismissed the note yet.
pub async fn shows_for(user: &User) -> laravel::Result<bool> {
    if user.meetup_privacy_hint_dismissed_at.is_some() {
        return Ok(false);
    }

    Meetup::query()
        .has_where(Meetup::leaders, User::id.eq(user.id))
        .exists()
        .await
}

/// `dismiss()`: remembered for good, per user.
pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let mut user = user;
    user.update()
        .meetup_privacy_hint_dismissed_at(Some(crate::php::date::stored_now()?))
        .await?;

    Ok(Redirect::back())
}
