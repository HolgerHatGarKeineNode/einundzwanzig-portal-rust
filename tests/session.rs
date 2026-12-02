use laravel::Application;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

fn app_with_session_lifetime(minutes: &'static str) -> Application {
    app::testing::configure().with_env("SESSION_LIFETIME", minutes).create()
}

/// OLD's .env sets `SESSION_LIFETIME=999999` (about 694 days); with 2 h users would be
/// logged out between two visits.
fn app_with_old_session_lifetime() -> Application {
    app_with_session_lifetime("999999")
}

fn app_with_default_session_lifetime() -> Application {
    app_with_session_lifetime("120")
}

/// `Max-Age` of the session and XSRF cookies, in that order.
fn cookie_max_ages(response: &TestResponse) -> [Option<u64>; 2] {
    let max_age = |name: &str| {
        response
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|value| value.to_str().ok())
            .filter(|value| value.starts_with(&format!("{name}=")))
            .find_map(|value| {
                value
                    .split(';')
                    .find_map(|attribute| attribute.trim().strip_prefix("Max-Age="))
                    .and_then(|seconds| seconds.parse().ok())
            })
    };
    [max_age(&laravel::config().session.cookie), max_age("XSRF-TOKEN")]
}

#[laravel::test(app = app_with_old_session_lifetime)]
async fn the_session_cookies_live_as_long_as_old_configures_them(app: Application) {
    let response = app.get("/welcome").await;

    assert_eq!(cookie_max_ages(&response), [Some(999_999 * 60); 2]);
}

#[laravel::test(app = app_with_default_session_lifetime)]
async fn the_session_lifetime_follows_the_env(app: Application) {
    let response = app.get("/welcome").await;

    assert_eq!(cookie_max_ages(&response), [Some(120 * 60); 2]);
}
