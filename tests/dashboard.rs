use app::http::handlers::pages::dashboard::sparkline;
use app::models::{City, Country, Meetup, MeetupEvent, User};
use app::testing::portal_country;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::date;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn a_sparkline_counts_members_up_to_the_first_of_each_month() {
    let dates = [at("2026-01-15T10:00:00Z"), at("2026-03-10T08:00:00Z")];
    assert_eq!(sparkline(&dates, date(2026, 4, 20)), vec![0, 1, 1, 2]);
    assert_eq!(sparkline(&dates, date(2026, 1, 20)), vec![0]);
    assert_eq!(sparkline(&[], date(2026, 1, 20)), vec![0]);

    // Seven years in twelve points: every seventh month, as Carbon's fractional diffInMonths rounds up.
    let long = [
        at("2020-01-05T00:00:00Z"),
        at("2020-08-01T00:00:00Z"),
        at("2026-11-30T00:00:00Z"),
    ];
    let points = sparkline(&long, date(2026, 12, 2));
    assert_eq!(points.len(), 12);
    assert_eq!(points[..3], [0, 2, 2]);
    // A join at midnight on the first counts for that month already (Carbon's `<=`).
    assert_eq!(
        sparkline(&long, date(2020, 12, 2)),
        vec![0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2]
    );
}

async fn meetup(name: &str, slug: &str, country_code: &str) -> laravel::Result<Meetup> {
    let country = match Country::query().filter(Country::code.eq(country_code)).first().await? {
        Some(country) => country,
        None => create!(Country::factory() { code: country_code, name: country_code.to_uppercase() }).await?,
    };
    let city = create!(City::factory() { country: &country, name: format!("{name} Stadt") }).await?;

    create!(Meetup::factory() { city: &city, name: name, slug: slug }).await
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page_without_remembering_the_dashboard(app: Application) -> laravel::Result<()> {
    portal_country().await?;

    app.get("/de/dashboard")
        .await
        .assert_status(302)
        .assert_header(
            "location",
            &format!("{}/login", laravel::config().app.url.trim_end_matches('/')),
        )
        .assert_session_missing("url.intended");

    Ok(())
}

#[laravel::test]
async fn an_empty_dashboard_has_every_list_empty(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let user = User::factory().create().await?;

    app.get("/de/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Dashboard")
        .has_count("upcomingEvents", 0)
        .has_count("myMeetups", 0)
        .has_count("topCountries", 0)
        .has_count("topMeetups", 0)
        .has_count("activities", 0);

    Ok(())
}

#[laravel::test]
async fn the_dashboard_shows_my_meetups_dates_and_the_rankings(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let franken = meetup("Franken", "franken", "de").await?;
    let wien = meetup("Wien", "wien", "at").await?;
    create!(Country::factory() { code: "ch" }).await?;
    franken.leaders().attach(&user).await?;
    wien.users().attach(&user).await?;
    wien.users().attach(&other).await?;
    let next = create!(MeetupEvent::factory() { meetup: &wien, start: laravel::now().plus(2.days()) }).await?;
    create!(MeetupEvent::factory() { meetup: &wien, start: laravel::now().minus(2.days()) }).await?;
    let url = |path: &str| format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'));

    let page = app.get("/ch/dashboard").acting_as(&user).await;
    page.assert_inertia()
        .has_count("upcomingEvents", 1)
        .equals("upcomingEvents.0.id", next.id)
        .equals(
            "upcomingEvents.0.url",
            url(&format!("at/meetup/wien/event/{}", next.id)),
        )
        .has_count("myMeetups", 2)
        .equals("myMeetups.0.name", "Franken")
        .equals("myMeetups.0.url", url("ch/meetup/franken"))
        .equals("myMeetups.0.is_leader", true)
        .equals("myMeetups.0.edit_url", url(&format!("ch/meetup-edit/{}", franken.id)))
        .equals("myMeetups.1.create_event_url", serde_json::Value::Null)
        .equals("topCountries.0.code", "at")
        .equals("topCountries.0.user_count", 2)
        .equals("topCountries.0.url", url("at/map"))
        .equals("topMeetups.0.name", "Wien")
        .equals("topMeetups.0.users_count", 2)
        .equals("topMeetups.0.url", url("at/meetup/wien"))
        .has_count("activities", 4);

    Ok(())
}

/// Issue #157: both dashboard lists carry an event's own title; `"0"` is none, as PHP reads it.
#[laravel::test]
async fn the_dashboard_lists_carry_the_event_title(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let erfurt = meetup("Bitcoin Meetup Erfurt", "erfurt", "de").await?;
    erfurt.users().attach(&user).await?;
    create!(MeetupEvent::factory() {
        meetup: &erfurt,
        start: laravel::now().plus(7.days()),
        title: Some("Einsteigerabend"),
    })
    .await?;
    create!(MeetupEvent::factory() {
        meetup: &erfurt,
        start: laravel::now().plus(14.days()),
        title: Some("0"),
    })
    .await?;

    app.get("/de/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("upcomingEvents.0.title", "Einsteigerabend")
        .equals("upcomingEvents.1.title", serde_json::Value::Null)
        .satisfies("activities", |activities: Vec<serde_json::Value>| {
            activities.iter().any(|activity| activity["title"] == "Einsteigerabend")
                && activities.iter().all(|activity| activity["title"] != "0")
        });

    Ok(())
}
