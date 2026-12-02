use app::http::redirect_page::{RedirectPage, stays_on_site};
use laravel::testing::prelude::*;

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

#[laravel::test]
async fn the_root_redirects_to_the_welcome_page_relatively(app: Application) {
    app.get("/")
        .await
        .assert_status(302)
        .assert_header("location", "welcome")
        .assert_header("content-type", "text/html; charset=utf-8")
        .assert_see("Redirecting to <a href=\"welcome\">welcome</a>.");
}

#[laravel::test]
async fn old_portal_urls_redirect_to_their_new_pages(app: Application) {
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
}

#[laravel::test]
async fn venues_moved_permanently_to_courses_without_a_cache_header(app: Application) {
    app.get("/de/venues")
        .await
        .assert_status(301)
        .assert_header("location", "/de/courses")
        .assert_header_missing("cache-control");
}

/// The PHP app put the country through `rawurlencode`, so a crafted segment stays one path segment.
#[laravel::test]
async fn venues_keeps_a_crafted_country_inside_its_own_segment(app: Application) {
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
}

/// Symfony splits the decoded path at the `/` of a `%2F`, and no PHP route matches the result.
#[laravel::test]
async fn a_country_segment_with_a_slash_is_not_found(app: Application) {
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
    assert_eq!(RedirectPage::to("//evil.com/x").into_response().status().as_u16(), 500);
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page_or_told_they_are_unauthenticated(app: Application) {
    for path in ["/dashboard", "/de/settings"] {
        app.get(path)
            .await
            .assert_status(302)
            .assert_header("location", &app_url("login"));
    }

    app.get("/dashboard")
        .header("accept", "application/json")
        .await
        .assert_status(401)
        .assert_json(json!({ "message": "Unauthenticated." }));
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
