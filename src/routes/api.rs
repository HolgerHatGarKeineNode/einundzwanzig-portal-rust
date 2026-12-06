use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::guards::SanctumTokens;
use crate::http::handlers::auth::{lightning, mobile_tokens};
use crate::http::handlers::{
    btc_map_communities, changes, cities, countries, courses, error_pages, lecturers, meetup_event_months,
    meetup_events, meetup_leaders, meetup_options, meetups, mobile_meetups, nostr_plebs, user, verein_gated_meetups,
};
use crate::http::middleware::{html_errors_for_browsers, verein_gate_token};

pub fn routes(route: &mut Router) {
    route
        .middleware((html_errors_for_browsers, Throttle::per_minute(60)))
        .group(|route| {
            // The PHP app's `MeetupController`: `index` takes the API token its route group lacked,
            // and `ical` was retired with `abort(404)`.
            route
                .get("/meetup", meetup_options::index)
                .middleware(Authenticate::via::<SanctumTokens>());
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
            route.patch("/user", user::update);
        });

    // Signing in. Every answer is JSON, also to a wallet that doesn't ask for it, so these stay
    // outside `html_errors_for_browsers`. Unlike the PHP app, the wallet callback, which creates
    // an account for every new key, is throttled per address under its own counter: 10 a minute
    // is a login every six seconds after a burst of ten, also for a custodial wallet calling for
    // all its users from one address. The error poll stays unthrottled, as in the PHP app.
    route
        .get("/lnurl-auth-callback", lightning::callback)
        .middleware(Throttle::per_minute(10).bucket("lnurl-callback"));
    route.post("/check-auth-error", lightning::check_error);
    route.middleware(Throttle::per_minute(30)).group(|route| {
        route.get("/nostr-login-callback", mobile_tokens::nostr_callback);
        route.get("/mobile/nostr/challenge", mobile_tokens::challenge);
        route.post("/mobile/nostr/token", mobile_tokens::nostr_token);
        route.post("/mobile/token", mobile_tokens::store);
    });
    route
        .delete("/mobile/token", mobile_tokens::destroy)
        .middleware((Authenticate::via::<SanctumTokens>(), Throttle::per_minute(30)));

    // The router takes one parameter name per path segment, and the months route above named
    // this one `{date}`; the handlers read it by position. PHP: `{meetupEvent}`.
    route
        .middleware((Authenticate::via::<SanctumTokens>(), Throttle::per_minute(60)))
        .group(|route| {
            use crate::http::handlers::{
                course_events, course_logos, lecturer_avatars, meetup_event_rsvps, meetup_leadership, meetup_logos,
                my_cities, my_lecturers, my_meetup_events, my_meetups,
            };

            route.post("/meetup-events", meetup_events::store);
            route.patch("/meetup-events/{date}", meetup_events::update);
            route.get("/my-meetup-events", my_meetup_events::index);
            route.get("/my-meetup-events/{meetupEvent}", my_meetup_events::show);
            route.get("/meetup-events/{date}/rsvp", meetup_event_rsvps::show);
            route.post("/meetup-events/{date}/rsvp", meetup_event_rsvps::store);

            // PHP binds `my-meetups/{meetup:slug}` for writes and `my-meetups/{meetup}` by id
            // for the read; one segment name serves both here.
            route.post("/meetup", meetups::store);
            route.patch("/meetup/{meetup}", meetups::update);
            route.post("/meetup/{meetup}/logo", meetup_logos::store);
            route.get("/meetup/{meetup}/leaders", meetup_leadership::index);
            route.post("/meetup/{meetup}/leaders", meetup_leadership::store);
            route.delete("/meetup/{meetup}/leaders/{user}", meetup_leadership::destroy);
            route.get("/my-meetups", my_meetups::index);
            route.get("/my-meetups/{meetup}", my_meetups::show);
            route.post("/my-meetups/{meetup}", my_meetups::store);
            route.delete("/my-meetups/{meetup}", my_meetups::destroy);
            route.post("/cities", cities::store);
            route.patch("/cities/{city}", cities::update);
            route.get("/my-cities", my_cities::index);
            route.get("/my-cities/{city}", my_cities::show);
            route.post("/lecturers", lecturers::store);
            route.patch("/lecturers/{lecturer}", lecturers::update);
            route.post("/lecturers/{lecturer}/avatar", lecturer_avatars::store);
            route.get("/my-lecturers", my_lecturers::index);
            route.get("/my-lecturers/{lecturer}", my_lecturers::show);
            route.post("/courses", courses::store);
            route.patch("/courses/{course}", courses::update);
            route.post("/courses/{course}/logo", course_logos::store);
            // PHP: `{courseEvent}`.
            route.get("/course-events", course_events::index);
            route.post("/course-events", course_events::store);
            route.patch("/course-events/{course_event}", course_events::update);
        });

    route
        .middleware((Authenticate::via::<SanctumTokens>(), Throttle::per_minute(60)))
        .group(|route| {
            use crate::http::handlers::webhook_subscriptions;

            route.get("/webhook-subscriptions", webhook_subscriptions::index);
            route.post("/webhook-subscriptions", webhook_subscriptions::store);
            route.patch(
                "/webhook-subscriptions/{webhook_subscription}",
                webhook_subscriptions::update,
            );
            route.delete(
                "/webhook-subscriptions/{webhook_subscription}",
                webhook_subscriptions::destroy,
            );
        });

    // The PHP app answers an unknown API path with `{"message": ""}`, abort(404)'s empty message.
    route.fallback(error_pages::fallback);
}
