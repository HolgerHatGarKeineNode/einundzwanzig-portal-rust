use laravel::db::{self, col};
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::http::handlers::meetup_privacy_hint;
use crate::http::handlers::pages::{dashboard, meetup_landing};
use crate::http::pages::AuthUser;
use crate::localization::{self, Domain, languages::FALLBACK_LANG_COUNTRY};
use crate::models::{Meetup, User};
use crate::{board, tags};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let session = request.session().ok();
        let (user, can, privacy_hint, led_meetups) = match request.user::<User>().await? {
            Some(user) => (
                Some(AuthUser::of(&user).await?),
                // Shows the editorial and board links; each page checks its gate itself.
                Some(json!({ "moderateTags": tags::is_editor(&user), "reviewWebhooks": board::allows(&user) })),
                meetup_privacy_hint::shows_for(&user)
                    .await?
                    .then(|| json!({ "dismissUrl": crate::http::url::to("meetup-privacy-hint") })),
                led_meetups(request, &user).await?,
            ),
            None => (None, None, None, Vec::new()),
        };
        let country = request
            .route("country")
            .map_or_else(|| Domain::current().country, str::to_lowercase);
        let lang_country = session
            .as_ref()
            .and_then(|session| session.get::<String>("lang_country"))
            .unwrap_or_else(|| FALLBACK_LANG_COUNTRY.to_owned());
        let translations = localization::frontend::shared().await?;

        Ok(props! {
            appName => laravel::config().app.name.clone(),
            status => session.as_ref().and_then(|session| session.get::<String>("status")),
            auth => props! { user => user, can => can },
            meetupPrivacyHint => privacy_hint,
            ledMeetups => led_meetups,
            country => country,
            locale => localization::locale(),
            langCountry => lang_country,
            translations => inertia::once(async move || Value::clone(&translations.lines)).once_as(translations.cache_key),
            // The intended URL is remembered by `redirect_guests` when a guest opens a protected page.
            loginUrl => crate::http::url::to("login"),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}

/// A meetup the signed-in user leads, as the sidebar lists it under "Meetups".
#[derive(Serialize)]
struct LedMeetup {
    name: String,
    short_name: String,
    url: String,
    current: bool,
}

/// The PHP sidebar's `$myMeetups` (issue #45): the meetups the user leads by `meetup_user.is_leader`, not by
/// `created_by`, ordered by name and linked under each meetup's own country. The sidebar renders on every page, so
/// this is one query however many meetups the user leads.
async fn led_meetups(request: &Request, user: &User) -> laravel::Result<Vec<LedMeetup>> {
    let rows: Vec<(String, String, String)> = db::table("meetups")
        .join("cities", col("cities.id").eq(col("meetups.city_id")))
        .join("countries", col("countries.id").eq(col("cities.country_id")))
        .filter(db::exists(db::table("meetup_user").filter(
            col("meetup_user.meetup_id").eq(col("meetups.id"))
                & col("meetup_user.user_id").eq(user.id)
                & col("meetup_user.is_leader").eq(true),
        )))
        .order_by("meetups.name")
        .order_by("meetups.id")
        .select(["meetups.name", "meetups.slug", "countries.code"])
        .get()
        .await?;
    // `routeIs('meetups.landingpage')` and that page's slug: the meetup's event pages light nothing here.
    let current_slug = request
        .route_is(meetup_landing::show)
        .then(|| request.route("slug"))
        .flatten();

    Ok(rows
        .into_iter()
        .map(|(name, slug, code)| LedMeetup {
            short_name: Meetup::shorten(&name).to_owned(),
            url: dashboard::landing_url(&code.to_lowercase(), &slug),
            current: current_slug == Some(slug.as_str()),
            name,
        })
        .collect())
}
