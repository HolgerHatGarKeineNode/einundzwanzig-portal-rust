use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::guards::SanctumTokens;
use crate::http::handlers::{
    btc_map_communities, changes, cities, countries, courses, lecturers, meetup_event_months, meetup_events,
    meetup_leaders, meetups, mobile_meetups, nostr_plebs, user, verein_gated_meetups,
};
use crate::http::middleware::{html_errors_for_browsers, verein_gate_token};

pub fn routes(route: &mut Router) {
    route
        .middleware((html_errors_for_browsers, Throttle::per_minute(60)))
        .group(|route| {
            // The PHP app's `MeetupController`: `index` needs a user the throttled public group never
            // has, and `ical` was retired with `abort(404)`.
            route.get("/meetup", async || laravel::abort_with(401, ""));
            route.get("/meetup/ical", async || laravel::abort_with(404, ""));
            route.get("/cities", cities::index);
            route.get("/countries", countries::index);
            route.get("/courses", courses::index);
            route.get("/courses/{course}", courses::show);
            route.get("/lecturers", lecturers::index);
            route.get("/lecturers/{lecturer}", lecturers::show);
            route.get("/nostrplebs", nostr_plebs::index);
            route.get("/meetups", meetups::index);
            route.get("/mobile/meetups", mobile_meetups::index);
            route.get("/meetup-leaders", meetup_leaders::index);
            route.get("/meetup-events", meetup_events::index);
            route.get("/meetup-events/{date}", meetup_event_months::show);
            route.get("/btc-map-communities", btc_map_communities::index);
            route.get("/changes", changes::index);
        });

    route
        .middleware((html_errors_for_browsers, Throttle::per_minute(60), verein_gate_token))
        .group(|route| {
            route.get("/verein/gated-meetups", verein_gated_meetups::index);
        });

    route
        .middleware((Authenticate::via::<SanctumTokens>(), Throttle::per_minute(60)))
        .group(|route| {
            route.get("/user", user::show);
        });

    // The PHP app answers an unknown API path with `{"message": ""}`, abort(404)'s empty message.
    route.fallback(async || laravel::abort_with(404, ""));
}
