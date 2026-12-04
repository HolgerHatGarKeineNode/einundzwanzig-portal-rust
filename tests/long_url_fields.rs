//! The API half of the PHP app's `LongUrlFieldsTest` (issue #164): every URL field of the API
//! requests takes 2048 characters and refuses 2049, and the Signal link fits its 510-character
//! column. The columns are text in the schema already.

use app::models::{CourseEvent, Lecturer, Meetup, MeetupEvent, PersonalAccessToken, User};
use laravel::http::client;
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn token(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

fn url_of_length(length: usize) -> String {
    let prefix = "https://example.com/?q=";
    format!("{prefix}{}", "a".repeat(length - prefix.len()))
}

/// The request body around one URL.
type Body = Box<dyn Fn(String) -> Value>;

/// Whether `key` is among the validation errors of the answer, which is a 422 when it is.
async fn refuses(app: &Application, method: &str, path: &str, bearer: &str, body: Value, key: &str) -> bool {
    let request = match method {
        "POST" => app.post(path),
        _ => app.patch(path),
    };
    let response = request.token(bearer).json(body).await;
    let errors = response.json()["errors"].clone();
    let refused = errors.get(key).is_some();
    if refused {
        response.assert_unprocessable();
    }
    refused
}

#[laravel::test]
async fn every_api_url_field_takes_2048_characters_and_refuses_2049(app: Application) -> laravel::Result<()> {
    let _http = client::fake();
    let _queue = queue::fake();
    let user = User::factory().create().await?;
    let bearer = token(&user).await?;
    let meetup = create!(Meetup::factory() { created_by: user.id }).await?;
    meetup.promote_leader(user.id).await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup, created_by: user.id }).await?;
    let course_event = create!(CourseEvent::factory() { created_by: user.id }).await?;
    let lecturer = create!(Lecturer::factory() { created_by: user.id }).await?;

    let links = |url: String| json!({ "links": [{ "url": url }] });
    let single = |field: &'static str| move |url: String| json!({ field: url });
    let cases: Vec<(&str, String, Body, &str)> = vec![
        ("POST", "/api/meetup-events".into(), Box::new(single("link")), "link"),
        ("POST", "/api/meetup-events".into(), Box::new(links), "links.0.url"),
        (
            "PATCH",
            format!("/api/meetup-events/{}", event.id),
            Box::new(single("link")),
            "link",
        ),
        (
            "PATCH",
            format!("/api/meetup-events/{}", event.id),
            Box::new(links),
            "links.0.url",
        ),
        ("POST", "/api/course-events".into(), Box::new(single("link")), "link"),
        (
            "PATCH",
            format!("/api/course-events/{}", course_event.id),
            Box::new(single("link")),
            "link",
        ),
        (
            "POST",
            "/api/meetup".into(),
            Box::new(single("telegram_link")),
            "telegram_link",
        ),
        ("POST", "/api/meetup".into(), Box::new(single("webpage")), "webpage"),
        (
            "PATCH",
            format!("/api/meetup/{}", meetup.id),
            Box::new(single("telegram_link")),
            "telegram_link",
        ),
        (
            "PATCH",
            format!("/api/meetup/{}", meetup.id),
            Box::new(single("webpage")),
            "webpage",
        ),
        ("POST", "/api/lecturers".into(), Box::new(single("website")), "website"),
        (
            "PATCH",
            format!("/api/lecturers/{}", lecturer.id),
            Box::new(single("website")),
            "website",
        ),
    ];

    for (method, path, body, key) in &cases {
        assert!(
            !refuses(&app, method, path, &bearer, body(url_of_length(2048)), key).await,
            "{method} {path} refused 2048 characters of {key}"
        );
        assert!(
            refuses(&app, method, path, &bearer, body(url_of_length(2049)), key).await,
            "{method} {path} took 2049 characters of {key}"
        );
    }

    Ok(())
}

#[laravel::test]
async fn the_signal_link_is_limited_to_its_510_character_column(app: Application) -> laravel::Result<()> {
    let _http = client::fake();
    let _queue = queue::fake();
    let user = User::factory().create().await?;
    let bearer = token(&user).await?;
    let meetup = create!(Meetup::factory() { created_by: user.id }).await?;

    for (method, path) in [
        ("POST", "/api/meetup".to_owned()),
        ("PATCH", format!("/api/meetup/{}", meetup.id)),
    ] {
        let signal = |length: usize| json!({ "signal": "a".repeat(length) });
        assert!(
            !refuses(&app, method, &path, &bearer, signal(510), "signal").await,
            "{method}"
        );
        assert!(
            refuses(&app, method, &path, &bearer, signal(511), "signal").await,
            "{method}"
        );
    }

    Ok(())
}
