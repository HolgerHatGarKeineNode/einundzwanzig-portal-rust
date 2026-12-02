use laravel::inertia;
use laravel::prelude::*;

/// Pages for development only; `src/app.rs` registers them in the local environment.
pub fn routes(route: &mut Router) {
    route.get("/dev/showcase", async || inertia::render("Dev/Showcase", ()));
}
