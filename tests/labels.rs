//! Names, titles and locations are squished on save: every run of whitespace, line breaks
//! included, becomes one space, and the ends are trimmed (owner decision B1, P9 WP4). The PHP app
//! kept line breaks inside a label. Slugs stay what the PHP rule made of the same input.

use app::models::{City, Course, Lecturer, Meetup, MeetupEvent, PersonalAccessToken, User};
use laravel::model::create;
use laravel::testing::prelude::*;

const MESSY: &str = "  Einundzwanzig\r\n\r\n Köln\u{2028}am\tRhein\u{A0} ";
const CLEAN: &str = "Einundzwanzig Köln am Rhein";

async fn token(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

#[laravel::test]
async fn a_meetup_name_loses_its_line_breaks_but_not_its_slug(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let city = City::factory().create().await?;
    let bearer = token(&user).await?;

    let created = app
        .post("/api/meetup")
        .token(&bearer)
        .json(json!({ "name": MESSY, "city_id": city.id }))
        .await;
    created.assert_created();
    assert_eq!(created.json()["data"]["name"], CLEAN);
    assert_eq!(created.json()["data"]["slug"], "einundzwanzig-koeln-am-rhein");

    let id = created.json()["data"]["id"].as_i64().unwrap();
    app.patch(format!("/api/meetup/{id}"))
        .token(&bearer)
        .json(json!({ "name": "Einundzwanzig\n\nBonn " }))
        .await
        .assert_ok()
        .assert_json_path("data.name", "Einundzwanzig Bonn");
    let meetup = Meetup::find_or_fail(id).await?;
    assert_eq!(meetup.name, "Einundzwanzig Bonn");
    assert_eq!(meetup.slug, "einundzwanzig-koeln-am-rhein");

    Ok(())
}

#[laravel::test]
async fn an_event_title_and_location_are_one_line(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = Meetup::factory().create().await?;
    meetup.leaders().attach(&leader).await?;
    let bearer = token(&leader).await?;

    let created = app
        .post("/api/meetup-events")
        .token(&bearer)
        .json(json!({
            "meetup_id": meetup.id,
            "start": "2030-05-14 19:00:00",
            "title": "Stammtisch\r\n\r\nim   Biergarten",
            "location": "\nKneipe\u{2029}am Eck\n",
            "description": "Line one\nline two",
        }))
        .await;
    created.assert_created();
    assert_eq!(created.json()["data"]["title"], "Stammtisch im Biergarten");
    assert_eq!(created.json()["data"]["location"], "Kneipe am Eck");
    // Prose keeps its line breaks.
    assert_eq!(created.json()["data"]["description"], "Line one\nline two");

    let id = created.json()["data"]["id"].as_i64().unwrap();
    app.patch(format!("/api/meetup-events/{id}"))
        .token(&bearer)
        .json(json!({ "title": " Neuer\n Titel ", "location": " \n\t " }))
        .await
        .assert_ok();
    let event = MeetupEvent::find_or_fail(id).await?;
    assert_eq!(event.title.as_deref(), Some("Neuer Titel"));
    assert_eq!(event.location, None);

    Ok(())
}

#[laravel::test]
async fn a_lecturer_and_a_course_name_are_one_line(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let bearer = token(&user).await?;

    let lecturer = app
        .post("/api/lecturers")
        .token(&bearer)
        .json(json!({ "name": "Satoshi\nNakamoto", "subtitle": "Autor\r\ndes Whitepapers" }))
        .await;
    lecturer.assert_created();
    assert_eq!(lecturer.json()["data"]["name"], "Satoshi Nakamoto");
    assert_eq!(lecturer.json()["data"]["subtitle"], "Autor des Whitepapers");
    assert_eq!(lecturer.json()["data"]["slug"], "satoshi-nakamoto");
    let lecturer_id = lecturer.json()["data"]["id"].as_i64().unwrap();

    let course = app
        .post("/api/courses")
        .token(&bearer)
        .json(json!({ "name": "Bitcoin\n\n101", "lecturer_id": lecturer_id }))
        .await;
    course.assert_created();
    assert_eq!(course.json()["data"]["name"], "Bitcoin 101");

    let course_id = course.json()["data"]["id"].as_i64().unwrap();
    app.patch(format!("/api/courses/{course_id}"))
        .token(&bearer)
        .json(json!({ "name": "Bitcoin\t\n201" }))
        .await
        .assert_ok();
    assert_eq!(Course::find_or_fail(course_id).await?.name, "Bitcoin 201");
    app.patch(format!("/api/lecturers/{lecturer_id}"))
        .token(&bearer)
        .json(json!({ "name": "Hal\r\nFinney" }))
        .await
        .assert_ok();
    let lecturer = Lecturer::find_or_fail(lecturer_id).await?;
    assert_eq!(lecturer.name, "Hal Finney");
    assert_eq!(lecturer.slug, "satoshi-nakamoto");

    Ok(())
}

#[laravel::test]
async fn a_name_that_differs_only_in_line_breaks_is_taken(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let city = City::factory().create().await?;
    create!(Meetup::factory() { name: "Einundzwanzig Ulm" }).await?;

    app.post("/api/meetup")
        .token(token(&user).await?)
        .json(json!({ "name": "einundzwanzig\nulm", "city_id": city.id }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"]);

    Ok(())
}
