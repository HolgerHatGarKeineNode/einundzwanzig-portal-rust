use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::SecurityHeaders;
use laravel::{Application, inertia, model};

use crate::http::middleware::{
    HandleInertiaRequests, default_cache_control, localize, php_back_fallback, reject_slashed_country, set_api_locale,
    set_timezone,
};
use crate::models::User;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, config| {
            routing
                .web(routes::web::routes)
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
                .web(|web| {
                    web.prepend(SecurityHeaders)
                        .append(localize)
                        .append(set_timezone)
                        .append(inertia::middleware(HandleInertiaRequests))
                        .append(default_cache_control)
                        .append(php_back_fallback)
                        .append(reject_slashed_country);
                })
                .api(|api| {
                    api.append(set_api_locale).append(default_cache_control);
                });
        })
}

pub fn create() -> Application {
    configure().create()
}
