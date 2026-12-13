use app::http::redirect::{on_site, stays_on_site};
use app::models::Country;
use laravel::http::Method;
use laravel::model::create;
use laravel::testing::prelude::*;

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

/// A redirect is the framework's: no body and no `Content-Type` (owner decision B1 WP3).
#[laravel::test]
async fn the_root_redirects_to_the_welcome_page_relatively(app: Application) {
    let response = app.get("/").await;

    response
        .assert_status(302)
        .assert_header("location", "welcome")
        .assert_header_missing("content-type");
    assert_eq!(response.text(), "");
}

/// Countries carrying these codes, as the `country` binder answers any other segment with a 404.
async fn countries(codes: &[&str]) -> laravel::Result<()> {
    for code in codes {
        create!(Country::factory() { code: *code }).await?;
    }

    Ok(())
}

#[laravel::test]
async fn old_portal_urls_redirect_to_their_new_pages(app: Application) -> laravel::Result<()> {
    countries(&["de", "at", "ch"]).await?;
    for (path, target) in [
        ("/de/meetup/overview", "de/meetups"),
        ("/at/meetup/world", "at/map"),
        ("/ch/meetup/meetup-events", "ch/meetups"),
    ] {
        app.get(path)
            .await
            .assert_status(302)
            .assert_header("location", &app_url(target))
            .assert_header("cache-control", "no-cache, private");
    }

    Ok(())
}

#[laravel::test]
async fn venues_moved_permanently_to_courses_without_a_cache_header(app: Application) -> laravel::Result<()> {
    countries(&["de"]).await?;

    app.get("/de/venues")
        .await
        .assert_status(301)
        .assert_header("location", "/de/courses")
        .assert_header_missing("cache-control");

    Ok(())
}

/// The PHP app put the country through `rawurlencode`, so a crafted segment stays one path segment.
#[laravel::test]
async fn venues_keeps_a_crafted_country_inside_its_own_segment(app: Application) -> laravel::Result<()> {
    countries(&["\\evil.com", "\r\nX-Injected: 1", "a b", "zz"]).await?;

    for (path, target) in [
        ("/%5Cevil.com/venues", "/%5Cevil.com/courses"),
        ("/%0d%0aX-Injected:%201/venues", "/%0D%0AX-Injected:%201/courses"),
        ("/a%20b/venues", "/a%20b/courses"),
        ("/zz/venues", "/zz/courses"),
    ] {
        app.get(path)
            .await
            .assert_status(301)
            .assert_header("location", target)
            .assert_header_missing("x-injected");
    }

    Ok(())
}

/// Laravel's `encodeParameter` escapes `%`, `?` and `#` before `rawurlencode`, so an encoded
/// country comes back exactly as the client sent it (Locations measured on the PHP app).
#[laravel::test]
async fn venues_encodes_a_country_like_laravels_route_url_generator(app: Application) -> laravel::Result<()> {
    countries(&["%2Fevil.com", "%5Cevil.com", "de?", "de#x", "50%25"]).await?;

    for (path, target) in [
        ("/%252Fevil.com/venues", "/%252Fevil.com/courses"),
        ("/%255Cevil.com/venues", "/%255Cevil.com/courses"),
        ("/de%3F/venues", "/de%3F/courses"),
        ("/de%23x/venues", "/de%23x/courses"),
        ("/50%2525/venues", "/50%2525/courses"),
    ] {
        app.get(path).await.assert_status(301).assert_header("location", target);
    }

    Ok(())
}

#[test]
fn route_parameters_are_encoded_like_laravel() {
    for (value, encoded) in [
        ("%2Fevil.com", "%252Fevil.com"),
        ("de?", "de%3F"),
        ("de#x", "de%23x"),
        ("\t", "%09"),
        ("\u{fc}", "%C3%BC"),
        ("a b", "a%20b"),
        ("%", "%25"),
        ("50%25", "50%2525"),
        ("a/b@c:d", "a/b@c:d"),
    ] {
        assert_eq!(app::php::route_parameter(value), encoded, "{value:?}");
    }
}

/// The PHP app answers these with a `302`; an unencoded tab or `ü` made no valid header here.
#[laravel::test]
async fn old_portal_urls_keep_an_unusual_country_in_one_encoded_segment(app: Application) -> laravel::Result<()> {
    countries(&["\t", "\u{fc}", "de?", "\\evil.com"]).await?;

    for (path, target) in [
        ("/%09/meetup/overview", "%09/meetups"),
        ("/%C3%BC/meetup/world", "%C3%BC/map"),
        ("/de%3F/meetup/meetup-events", "de%3F/meetups"),
        ("/%5Cevil.com/meetup/overview", "%5Cevil.com/meetups"),
    ] {
        app.get(path)
            .await
            .assert_status(302)
            .assert_header("location", &app_url(target));
    }

    Ok(())
}

/// A `%2F` stays inside the `{country}` parameter, and no country carries a code with a slash.
#[laravel::test]
async fn a_country_segment_with_a_slash_is_not_found(app: Application) -> laravel::Result<()> {
    countries(&["zz", "de"]).await?;

    for path in [
        "/%2Fevil.com/venues",
        "/%2Fevil.com/meetups",
        "/de%2Fx/meetups",
        "/%2Fevil.com/meetup/overview",
        "/de%2Fx/courses",
    ] {
        app.get(path)
            .header("accept", "application/json")
            .await
            .assert_not_found();
    }
    app.get("/zz/meetups").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_redirect_never_leaves_the_site(_app: Application) {
    for target in [
        "welcome",
        "/de/courses",
        "?page=2",
        &app_url("de/meetups"),
        &app_url(""),
    ] {
        assert!(stays_on_site(target), "{target}");
    }
    for target in [
        "//evil.com/courses",
        "/\\evil.com/courses",
        "\\\\evil.com",
        " //evil.com",
        "https://evil.com/",
        "javascript:alert(1)",
        "/de\r\nX-Injected: 1",
        &format!("{}.evil.com/", laravel::config().app.url.trim_end_matches('/')),
    ] {
        assert!(!stays_on_site(target), "{target}");
    }
    assert_eq!(
        on_site("//evil.com/x").unwrap_err().into_response().status().as_u16(),
        500
    );
    assert_eq!(
        on_site("/de/courses").unwrap().into_response().headers()["location"],
        "/de/courses"
    );
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page_or_told_they_are_unauthenticated(app: Application) {
    for path in ["/dashboard", "/de/settings"] {
        let response = app.get(path).await;
        response
            .assert_status(302)
            .assert_header("location", &app_url("login"))
            .assert_header_missing("content-type")
            .assert_session_has("url.intended", app_url(path.trim_start_matches('/')));
        assert_eq!(response.text(), "", "{path}");
    }

    app.get("/dashboard")
        .header("accept", "application/json")
        .await
        .assert_status(401)
        .assert_json(json!({ "message": "Unauthenticated." }));
}

/// `redirect()->guest()`: a guest's form post remembers the page it came from, so the login leads
/// back there. The native `Authenticate` remembers `GET` pages only. A foreign page is not kept.
#[laravel::test]
async fn a_guests_form_post_remembers_the_page_it_came_from(app: Application) {
    app.post("/tags")
        .from(&app_url("de/meetup-create"))
        .await
        .assert_redirect_to(app_url("login"))
        .assert_session_has("url.intended", app_url("de/meetup-create"));
    app.post("/tags")
        .from("https://elsewhere.example/page")
        .await
        .assert_redirect_to(app_url("login"))
        .assert_session_missing("url.intended");
}

#[laravel::test]
async fn error_pages_answer_with_their_status_or_not_found(app: Application) {
    for (path, status) in [
        ("/error/418", 418),
        ("/error/503", 503),
        ("/error/399", 404),
        ("/error/600", 404),
        ("/error/4180", 404),
        ("/error/abc", 404),
    ] {
        app.get(path)
            .header("accept", "application/json")
            .await
            .assert_status(status)
            .assert_json(json!({ "message": "" }));
    }
}

#[laravel::test]
async fn an_unknown_page_is_not_found(app: Application) {
    app.get("/no/such/page")
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json(json!({ "message": "" }));
}

/// `NoPasswordRoutesTest`: the starter kit's password flows are gone; nobody signs in with a password,
/// and their paths answer as every unknown path does.
#[laravel::test]
async fn there_is_no_password_page(app: Application) -> laravel::Result<()> {
    let user = app::models::User::factory().create().await?;
    for path in [
        "/forgot-password",
        "/reset-password/some-token",
        "/confirm-password",
        "/de/settings/password",
    ] {
        app.get(path).await.assert_not_found();
        app.get(path).acting_as(&user).await.assert_not_found();
        app.put(path).acting_as(&user).await.assert_not_found();
    }

    Ok(())
}

/// The PHP app's `CalendarStreamPickerUnknownCountryTest`: the router used to take any country
/// segment, so `/en/meetups` rendered with a missing flag and a country picker without "en". The
/// `country` binder answers a segment that no country's code matches, in any case, with a 404.
#[laravel::test]
async fn a_country_segment_that_no_country_carries_is_not_found(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "DE", name: "Deutschland" }).await?;

    for path in ["/de/meetups", "/DE/meetups"] {
        app.get(path).await.assert_ok();
    }
    for path in ["/en/meetups", "/en/map", "/en/dashboard", "/en/meetup/overview"] {
        app.get(path)
            .header("accept", "application/json")
            .await
            .assert_not_found()
            .assert_json(json!({ "message": "" }));
    }

    Ok(())
}

/// The fallback route takes only `GET` and `HEAD` (laravel-rust 0.3.0, routing.md#fallback-routes):
/// any other method on an unknown path is not found before the CSRF check runs, so a forged form
/// to a missing page is a `404`, not a CSRF refusal.
#[laravel::test]
async fn unmatched_web_paths_answer_every_method_with_not_found(app: Application) {
    for path in ["/parity-no-such-page", "/de/settings/password"] {
        for method in [Method::GET, Method::HEAD] {
            app.request(method, path)
                .await
                .assert_not_found()
                .assert_header_missing("allow");
        }
        for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
            app.request(method.clone(), path)
                .header("accept", "application/json")
                .await
                .assert_not_found()
                .assert_json(json!({ "message": "Not Found" }));
            app.request(method, path)
                .header("accept", "application/json")
                .header("sec-fetch-site", "cross-site")
                .await
                .assert_not_found();
        }
    }
}

/// Unknown API paths are not found for every method, as JSON without a session cookie. Until
/// laravel-rust 0.3.0 other methods got PHP's `405`; the owner adopted the native `404` (2026-12-13).
#[laravel::test]
async fn unmatched_api_paths_answer_every_method_with_json_not_found(app: Application) {
    for method in [
        Method::GET,
        Method::HEAD,
        Method::POST,
        Method::PUT,
        Method::PATCH,
        Method::DELETE,
    ] {
        app.request(method.clone(), "/api/no-such-page")
            .await
            .assert_not_found()
            .assert_header_missing("set-cookie");
    }
    app.post("/api/no-such-page")
        .await
        .assert_not_found()
        .assert_json(json!({ "message": "Not Found" }));
}

/// The binder runs where `SubstituteBindings` sorts in the PHP app, after `auth` and `throttle`:
/// a guest is sent to sign in and a throttled feed is refused before an unknown country is not
/// found. The tag moderation page sits in a group without `auth` there, so its 404 comes first.
#[laravel::test]
async fn an_unknown_country_is_not_found_after_sign_in_and_throttling(app: Application) {
    for path in [
        "/en/settings/profile",
        "/en/settings/webhooks",
        "/en/meetup-create",
        "/de%2Fx/settings/profile",
    ] {
        app.get(path)
            .await
            .assert_status(302)
            .assert_header("location", &app_url("login"));
    }
    app.get("/en/tags/moderation").await.assert_not_found();

    // The limiter refills as time passes, and 60 error pages take longer than a second to render.
    app.freeze_time();
    for _ in 0..60 {
        app.get("/en/meetup/stream-calendar").await.assert_not_found();
    }
    app.get("/en/meetup/stream-calendar").await.assert_status(429);
}
