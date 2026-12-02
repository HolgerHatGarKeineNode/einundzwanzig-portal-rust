use laravel::prelude::*;

use crate::http::handlers::pages::{
    cities, courses, docs, lecturers, meetup_events, meetup_landing, meetup_maps, meetups, misc, services, welcome,
};
use crate::http::handlers::{error_pages, images, meetup_calendars};
use crate::http::middleware::{redirect_guests, throttle_calendar};
use crate::http::redirect_page::RedirectPage;
use crate::http::url;

pub fn routes(route: &mut Router) {
    route.get("/", async || RedirectPage::to("welcome"));
    route.get("/welcome", welcome::show);
    route.get("/kaninchenbau", misc::kaninchenbau);
    route.get("/ki-assistent", misc::ki_assistent);
    route.get("/docs/websockets", docs::websockets);
    route.get("/docs/webhooks", docs::webhooks);
    route.get("/error/{code}", error_pages::show);
    route.get("/img/{*path}", images::show);
    route.get("/img-public/{*path}", images::show);
    route
        .get("/stream-calendar", meetup_calendars::show)
        .middleware(throttle_calendar);
    // The country in the path was never read; only the `country` query narrows the feed.
    route
        .get("/{country}/meetup/stream-calendar", meetup_calendars::show)
        .middleware(throttle_calendar);

    route.get("/{country}/meetups", meetups::index);
    route.get("/{country}/all-meetups", meetups::index_all);
    route.get("/{country}/{region}/meetups", meetups::index_region);
    route.get("/{country}/map", meetup_maps::show);
    route.get("/{country}/map-world", meetup_maps::world);
    route.get("/{country}/{region}/map", meetup_maps::region);
    route.get("/{country}/meetup/{meetup:slug}", meetup_landing::show);
    route.get("/{country}/meetup/{slug}/event/{meetup_event}", meetup_events::show);
    route.get("/{country}/meetup/meetup-events/l/{meetup_event}", meetup_events::show);
    route.get("/{country}/courses", courses::index);
    route.get("/{country}/course/{course}", courses::show);
    route.get("/{country}/course/{course}/event/{event}", courses::show_event);
    route.get("/{country}/lecturers", lecturers::index);
    route.get("/{country}/cities", cities::index);
    route.get("/{country}/{region}/cities", cities::index);
    route.get("/{country}/services", services::index);
    route.get("/{country}/service/{self_hosted_service:slug}", services::show);

    route.middleware(redirect_guests).group(|route| {
        route.get("/dashboard", async || RedirectPage::to(url::to("de/dashboard")));
        route.get("/{country}/settings", async || RedirectPage::to("settings/profile"));
    });

    // URLs of the old portal that are still linked from elsewhere.
    route.get("/{country}/meetup/overview", async |Params(country): Params<String>| {
        RedirectPage::to(url::to(&format!("{country}/meetups")))
    });
    route.get("/{country}/meetup/world", async |Params(country): Params<String>| {
        RedirectPage::to(url::to(&format!("{country}/map")))
    });
    route.get(
        "/{country}/meetup/meetup-events",
        async |Params(country): Params<String>| RedirectPage::to(url::to(&format!("{country}/meetups"))),
    );
    route.get("/{country}/venues", async |Params(country): Params<String>| {
        RedirectPage::permanent(format!("/{}/courses", crate::php::route_parameter(&country)))
    });

    // `abort(404)`: the JSON message is empty.
    route.fallback(async || laravel::abort_with(404, ""));
}
