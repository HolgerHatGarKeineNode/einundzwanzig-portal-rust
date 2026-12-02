use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::SecurityHeaders;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, default_cache_control, example_middleware};
use crate::models::User;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            // Like the PHP app, only web pages carry security headers; the API answers without them.
            middleware
                .remove::<SecurityHeaders>()
                .web(|web| {
                    web.prepend(SecurityHeaders)
                        .append(inertia::middleware(HandleInertiaRequests))
                        .append(example_middleware);
                })
                .api(|api| {
                    api.append(default_cache_control);
                });
        })
}

pub fn create() -> Application {
    configure().create()
}
