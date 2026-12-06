use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::SecurityHeaders;
use laravel::{Application, inertia, model};

use crate::http::middleware::{
    HandleInertiaRequests, default_cache_control, deny_framing, fallback_methods, localize, php_back_fallback,
    public_images_first, reject_slashed_country, set_api_locale, set_timezone,
};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, config| {
            routing
                .web(routes::web::routes)
                .web(routes::passport::web)
                .routes(routes::passport::routes)
                .routes(routes::ai::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");

            if config.app.env.is_local() {
                routing.web(routes::dev::routes);
            }
        })
        .with_middleware(|middleware, _| {
            // The PHP app trusts every proxy (`trustProxies(at: '*')`) and checks no host: partner
            // domains reach it by CNAME and get the German portal (see `localization::Domain`).
            // So nginx must overwrite X-Forwarded-For/-Proto/-Host (bridges.toml, `app-urls`).
            // Like the PHP app, only web pages carry security headers; the API answers without them.
            middleware
                .trust_proxies(["*"])
                .trust_hosts(["*"])
                .remove::<SecurityHeaders>()
                .append(public_images_first)
                .web(|web| {
                    // Outermost, so the responses the group's own middleware answers early (a 419
                    // from the CSRF check) carry Symfony's default too.
                    // `fallback_methods` answers before the session starts, as Laravel's router does.
                    web.prepend(SecurityHeaders)
                        .prepend(fallback_methods)
                        .prepend(default_cache_control)
                        .prepend(deny_framing)
                        .append(localize)
                        .append(set_timezone)
                        .append(inertia::middleware(HandleInertiaRequests))
                        .append(php_back_fallback)
                        .append(reject_slashed_country);
                })
                .api(|api| {
                    api.append(set_api_locale)
                        .append(default_cache_control)
                        .append(fallback_methods);
                });
        })
}

pub fn create() -> Application {
    configure().create()
}
