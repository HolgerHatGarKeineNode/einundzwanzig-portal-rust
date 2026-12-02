use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::welcome;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    // Design-system proof sheet: 404 outside the local environment.
    route.get("/dev/showcase", async || -> laravel::Result<inertia::Page> {
        laravel::abort_unless(laravel::config().app.env.is_local(), 404)?;
        Ok(inertia::render("Dev/Showcase", ()))
    });

    route.fallback(async || laravel::abort(404));
}
