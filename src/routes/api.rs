use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::SanctumTokens;
use crate::http::handlers::{cities, meetups, user};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.middleware(Throttle::per_minute(60)).group(|route| {
        route.get("/cities", cities::index);
        route.get("/meetups", meetups::index);
    });

    route
        .middleware((Authenticate::via::<SanctumTokens>(), Throttle::per_minute(60)))
        .group(|route| {
            route.get("/user", user::show);
        });
}
