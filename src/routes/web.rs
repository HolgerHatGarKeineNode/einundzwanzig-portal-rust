use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::auth::{lightning, login, logout, mobile};
use crate::http::handlers::pages::{
    cities, courses, dashboard, docs, lecturers, meetup_event_rsvps, meetup_events, meetup_landing, meetup_maps,
    meetups, misc, services, welcome,
};
use crate::http::handlers::settings::{api_tokens, appearance, identity_proof, link_identity, profile, timezone};
use crate::http::handlers::{api_docs, error_pages, images, lang_country_switch, meetup_calendars};
use crate::http::middleware::{known_country, redirect_authenticated, redirect_guests, throttle_calendar};
use crate::http::redirect;
use crate::http::url;
use crate::php;

pub fn routes(route: &mut Router) {
    route.get("/", async || redirect::on_site("welcome"));
    route.get("/welcome", welcome::show);
    route.get("/kaninchenbau", misc::kaninchenbau);
    route.get("/ki-assistent", misc::ki_assistent);
    route.get("/docs/api", api_docs::ui);
    route.get("/docs/api.json", api_docs::document);
    route.get("/docs/websockets", docs::websockets);
    route.get("/docs/webhooks", docs::webhooks);
    route.get("/error/{code}", error_pages::show);
    route.get("/change_lang_country/{lang_country}", lang_country_switch::show);
    route.get("/img/{*path}", images::show);
    route.get("/img-public/{*path}", images::show);
    route
        .get("/stream-calendar", meetup_calendars::show)
        .middleware(throttle_calendar);
    // The country in the path narrows nothing, only the `country` query does.
    route
        .get("/{country}/meetup/stream-calendar", meetup_calendars::show)
        .middleware((throttle_calendar, known_country));

    // A `{country}` segment that no country carries is not found.
    route.middleware(known_country).group(|route| {
        route.get("/{country}/meetups", meetups::index);
        route.get("/{country}/all-meetups", meetups::index_all);
        route.get("/{country}/{region}/meetups", meetups::index_region);
        route.get("/{country}/map", meetup_maps::show);
        route.get("/{country}/map-world", meetup_maps::world);
        route.get("/{country}/{region}/map", meetup_maps::region);
        route.get("/{country}/meetup/{slug}", meetup_landing::show);
        route.get("/{country}/meetup/{slug}/event/{meetup_event}", meetup_events::show);
        // The landing page's Livewire RSVP actions, open to guests as they were.
        route.post(
            "/{country}/meetup/{slug}/event/{meetup_event}/rsvp",
            meetup_event_rsvps::store,
        );
        route.get("/{country}/meetup/meetup-events/l/{meetup_event}", meetup_events::show);
        route.get("/{country}/courses", courses::index);
        route.get("/{country}/course/{course}", courses::show);
        route.get("/{country}/course/{course}/event/{event}", courses::show_event);
        route.get("/{country}/lecturers", lecturers::index);
        route.get("/{country}/cities", cities::index);
        route.get("/{country}/{region}/cities", cities::index);
        route.get("/{country}/services", services::index);
        route.get("/{country}/service/{self_hosted_service:slug}", services::show);
    });

    route.middleware(redirect_authenticated).group(|route| {
        route.get("/login", login::show);
        route.post("/login/nostr", login::store);
        route.get("/login/lightning", lightning::show);
        route.get("/auth/complete-lightning/{k1}", lightning::complete);
    });
    route.post("/logout", logout::store);

    // The mobile app's sign-in works for guests and, with a confirmation, for a signed-in user.
    // `throttle:30,1` is one counter for all of them, per user or IP address.
    route.middleware(Throttle::per_minute(30)).group(|route| {
        route.get("/auth/mobile", mobile::show);
        route.get("/auth/mobile/nostr", mobile::nostr_launcher);
        route.get("/auth/mobile/complete/{k1}", mobile::complete);
        route.get("/auth/mobile/signed/{*payload}", mobile::signed);
        route.get("/app/auth", mobile::handoff);
    });
    route
        .post("/auth/mobile/confirm", mobile::confirm)
        .middleware((redirect_guests, Throttle::per_minute(30)));
    // Livewire actions of the mobile page in the PHP app, so not throttled there either.
    route.get("/auth/mobile/status", mobile::status);
    route.post("/auth/mobile/switch-account", mobile::switch_account);

    route
        .get("/{country}/dashboard", dashboard::show)
        .middleware(known_country);

    route.middleware((redirect_guests, known_country)).group(|route| {
        route.get("/dashboard", async || redirect::on_site(url::to("de/dashboard")));
        route.get("/{country}/settings", async || redirect::on_site("settings/profile"));
        route.get("/{country}/settings/profile", profile::show);
        route.put("/{country}/settings/profile", profile::update);
        route.delete("/{country}/settings/profile", profile::destroy);
        route.put("/{country}/settings/timezone", timezone::update);
        route.get("/{country}/settings/appearance", appearance::show);
        route.get("/{country}/settings/api-tokens", api_tokens::index);
        route.post("/{country}/settings/api-tokens", api_tokens::store);
        route.delete("/{country}/settings/api-tokens/{token}", api_tokens::destroy);
        route.get("/{country}/settings/link-identity", link_identity::show);
        route.post("/{country}/settings/link-identity", link_identity::store);
        route.post("/{country}/settings/link-identity/proof", identity_proof::store);
        route.delete("/{country}/settings/link-identity/proof", identity_proof::destroy);
    });

    route.middleware((redirect_guests, known_country)).group(|route| {
        use crate::http::handlers::pages::{
            city_forms, course_event_forms, course_form_cities, course_forms, dashboard_meetups, lecturer_forms,
            meetup_event_cancellations, meetup_event_forms, meetup_form_cities, meetup_form_leaders, meetup_form_slugs,
            meetup_forms,
        };

        route.post("/{country}/dashboard/meetups", dashboard_meetups::store);
        route.delete("/{country}/dashboard/meetups/{meetup}", dashboard_meetups::destroy);
        route.get("/{country}/meetup-create", meetup_forms::create);
        route.post("/{country}/meetups", meetup_forms::store);
        route.get("/{country}/meetup-edit/{meetup}", meetup_forms::edit);
        route.put("/{country}/meetups/{meetup}", meetup_forms::update);
        route.get("/{country}/meetups/{meetup}/slug", meetup_form_slugs::show);
        route.post("/{country}/meetups/{meetup}/leaders", meetup_form_leaders::store);
        route.delete(
            "/{country}/meetups/{meetup}/leaders/{user}",
            meetup_form_leaders::destroy,
        );
        route.get("/{country}/meetup-cities", meetup_form_cities::index);
        route.post("/{country}/meetup-cities", meetup_form_cities::store);
        route.get("/{country}/city-create", city_forms::create);
        route.post("/{country}/cities", city_forms::store);
        route.get("/{country}/city-edit/{city}", city_forms::edit);
        route.put("/{country}/cities/{city}", city_forms::update);
        route.get("/{country}/lecturer-create", lecturer_forms::create);
        route.post("/{country}/lecturers", lecturer_forms::store);
        route.get("/{country}/lecturer-edit/{lecturer}", lecturer_forms::edit);
        route.put("/{country}/lecturers/{lecturer}", lecturer_forms::update);
        route.get("/{country}/course-create", course_forms::create);
        route.post("/{country}/courses", course_forms::store);
        route.get("/{country}/course-edit/{course}", course_forms::edit);
        route.put("/{country}/courses/{course}", course_forms::update);
        route.get("/{country}/course-cities", course_form_cities::index);
        route.post("/{country}/course-cities", course_form_cities::store);
        route.get("/{country}/course/{course}/events/create", course_event_forms::create);
        route.post("/{country}/course/{course}/events", course_event_forms::store);
        route.get(
            "/{country}/course/{course}/events/{course_event}/edit",
            course_event_forms::edit,
        );
        route.put(
            "/{country}/course/{course}/events/{course_event}",
            course_event_forms::update,
        );
        route.delete(
            "/{country}/course/{course}/events/{course_event}",
            course_event_forms::destroy,
        );
        route.get("/{country}/meetup/{meetup}/events/create", meetup_event_forms::create);
        route.post("/{country}/meetup/{meetup}/events", meetup_event_forms::store);
        route.get(
            "/{country}/meetup/{meetup}/events/{meetup_event}/edit",
            meetup_event_forms::edit,
        );
        route.put(
            "/{country}/meetup/{meetup}/events/{meetup_event}",
            meetup_event_forms::update,
        );
        route.delete(
            "/{country}/meetup/{meetup}/events/{meetup_event}",
            meetup_event_forms::destroy,
        );
        route.post(
            "/{country}/meetup/{meetup}/events/{meetup_event}/cancellation",
            meetup_event_cancellations::store,
        );
        route.delete(
            "/{country}/meetup/{meetup}/events/{meetup_event}/cancellation",
            meetup_event_cancellations::destroy,
        );
    });

    route.middleware((redirect_guests, known_country)).group(|route| {
        use crate::http::handlers::pages::service_forms;

        route.get("/{country}/service-create", service_forms::create);
        route.post("/{country}/services", service_forms::store);
        route.get("/{country}/service-edit/{self_hosted_service}", service_forms::edit);
        route.put("/{country}/service-edit/{self_hosted_service}", service_forms::update);
        route.delete("/{country}/service/{self_hosted_service:slug}", service_forms::destroy);
    });

    route
        .post("/tags", crate::http::handlers::tags::store)
        .middleware(redirect_guests);

    // The PHP app's moderation page sits in the optional-country group without `auth`: its binder
    // answers first, then the editor gate refuses a guest with `403` as any other non-editor.
    route.middleware(known_country).group(|route| {
        use crate::http::handlers::pages::tag_moderation::{self, approval, featured, position};

        route.get("/{country}/tags/moderation", tag_moderation::index);
        route.put("/{country}/tags/moderation/{tag}", tag_moderation::update);
        route.delete("/{country}/tags/moderation/{tag}", tag_moderation::destroy);
        route.post("/{country}/tags/moderation/{tag}/approval", approval::store);
        route.put("/{country}/tags/moderation/{tag}/featured", featured::update);
        route.put("/{country}/tags/moderation/{tag}/position", position::update);
    });

    route.middleware((redirect_guests, known_country)).group(|route| {
        use crate::http::handlers::settings::webhooks::{self, activity};

        route.get("/{country}/settings/webhooks", webhooks::index);
        route.post("/{country}/settings/webhooks", webhooks::store);
        route.put("/{country}/settings/webhooks/{webhook}", webhooks::update);
        route.delete("/{country}/settings/webhooks/{webhook}", webhooks::destroy);
        route.put("/{country}/settings/webhooks/{webhook}/activity", activity::update);
    });

    route
        .delete(
            "/meetup-privacy-hint",
            crate::http::handlers::meetup_privacy_hint::destroy,
        )
        .middleware(redirect_guests);

    route.middleware((redirect_guests, known_country)).group(|route| {
        use crate::http::handlers::pages::admin_webhooks::{self, approval, rejection};

        route.get("/{country}/admin/webhooks", admin_webhooks::index);
        route.post(
            "/{country}/admin/webhooks/{webhook_subscription}/approval",
            approval::store,
        );
        route.delete(
            "/{country}/admin/webhooks/{webhook_subscription}/approval",
            approval::destroy,
        );
        route.post(
            "/{country}/admin/webhooks/{webhook_subscription}/rejection",
            rejection::store,
        );
    });

    // The OpenStreetMap place picker's search, for the forms that place a record on the map.
    route
        .get("/osm/search", crate::http::handlers::osm_places::index)
        .middleware((redirect_guests, Throttle::per_minute(60)));

    // URLs of the old portal that are still linked from elsewhere. PHP put the raw country in the
    // header; encoded, a tab or a non-ASCII country still makes a valid one.
    route.middleware(known_country).group(|route| {
        route.get("/{country}/meetup/overview", async |Params(country): Params<String>| {
            legacy_redirect(&country, "meetups")
        });
        route.get("/{country}/meetup/world", async |Params(country): Params<String>| {
            legacy_redirect(&country, "map")
        });
        route.get(
            "/{country}/meetup/meetup-events",
            async |Params(country): Params<String>| legacy_redirect(&country, "meetups"),
        );
        route.get("/{country}/venues", async |Params(country): Params<String>| {
            redirect::on_site(format!("/{}/courses", php::route_parameter(&country))).map(Redirect::permanent)
        });
    });

    route.fallback(error_pages::fallback);
}

fn legacy_redirect(country: &str, page: &str) -> laravel::Result<Redirect> {
    redirect::on_site(url::to(&format!("{}/{page}", php::route_parameter(country))))
}
