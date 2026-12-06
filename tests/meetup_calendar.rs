use app::models::{City, Country, Meetup, MeetupEvent, Tag};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

struct Feed {
    meetup: Meetup,
    tag: Tag,
    upcoming: MeetupEvent,
    recently_cancelled: MeetupEvent,
    past: MeetupEvent,
    long_cancelled: MeetupEvent,
    elsewhere: MeetupEvent,
}

async fn feed() -> laravel::Result<Feed> {
    let germany = create!(Country::factory() { code: "de" }).await?;
    let austria = create!(Country::factory() { code: "at" }).await?;
    let city = create!(City::factory() { country: &germany }).await?;
    let vienna = create!(City::factory() { country: &austria }).await?;
    let meetup = create!(Meetup::factory() { city: &city, name: "Franken" }).await?;

    let upcoming = create!(MeetupEvent::factory() {
        meetup: &meetup,
        title: "",
        start: "2099-06-01T17:00:00Z".parse::<Timestamp>()?,
        end: "2099-06-01T19:00:00Z".parse::<Timestamp>()?,
        description: "Bring sats; and, \"friends\"\r\nsee you",
        link: "https://example.com/stammtisch",
        location: "  Kneipe am Eck  ",
    })
    .await?;
    let tag = Tag::factory().create().await?;
    upcoming.tags().attach(&tag).await?;

    let recently_cancelled = create!(MeetupEvent::factory() {
        meetup: &meetup,
        title: "Abgesagt",
        start: laravel::now().minus(10.days()),
        cancelled_at: laravel::now().minus(11.days()),
    })
    .await?;
    let past = create!(MeetupEvent::factory() { meetup: &meetup, start: laravel::now().minus(1.day()) }).await?;
    let long_cancelled = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().minus(31.days()),
        cancelled_at: laravel::now().minus(40.days()),
    })
    .await?;
    let viennese = create!(Meetup::factory() { city: &vienna }).await?;
    let elsewhere = create!(MeetupEvent::factory() {
        meetup: &viennese,
        start: "2099-07-01T17:00:00Z".parse::<Timestamp>()?,
        link: "not a url",
    })
    .await?;

    Ok(Feed {
        meetup,
        tag,
        upcoming,
        recently_cancelled,
        past,
        long_cancelled,
        elsewhere,
    })
}

fn uid(event: &MeetupEvent) -> String {
    format!("UID:meetup-event-{}@einundzwanzig.space", event.id)
}

/// The calendar without line folding.
fn unfolded(body: &str) -> String {
    body.replace("\r\n ", "")
}

#[laravel::test]
async fn the_feed_lists_upcoming_and_recently_cancelled_events(app: Application) -> laravel::Result<()> {
    let feed = feed().await?;

    let response = app.get("/stream-calendar?timezone=UTC&language=de").await;
    response
        .assert_ok()
        .assert_header("content-type", "text/calendar; charset=utf-8")
        .assert_header_present("x-ratelimit-limit");
    let body = response.text();
    assert!(
        body.lines().all(|line| line.trim_end_matches('\r').len() <= 75),
        "unfolded lines:\n{body}"
    );
    let body = unfolded(&body);

    for event in [&feed.upcoming, &feed.recently_cancelled, &feed.elsewhere] {
        assert!(body.contains(&uid(event)), "missing {}", event.id);
    }
    for event in [&feed.past, &feed.long_cancelled] {
        assert!(!body.contains(&uid(event)), "listed {}", event.id);
    }

    let fallback = format!(
        "{}/img/einundzwanzig-horizontal.png",
        laravel::config().app.url.trim_end_matches('/')
    );
    let upcoming = event_block(&body, &feed.upcoming);
    for line in [
        "SUMMARY:Franken",
        "DTSTART:20990601T170000Z",
        "DTEND:20990601T190000Z",
        &format!(
            "DESCRIPTION:[{}]\\n\\nBring sats\\; and\\, \\\"friends\\\"\\nsee you",
            feed.tag.display_name("de")
        ),
        "STATUS:CONFIRMED",
        "URL:https://example.com/stammtisch",
        &format!("IMAGE;VALUE=URI;FMTTYPE=image/png;DISPLAY=BADGE:{fallback}"),
        "LOCATION:Kneipe am Eck",
    ] {
        assert!(
            upcoming.lines().any(|candidate| candidate == line),
            "no `{line}` in:\n{upcoming}"
        );
    }
    let sequence = feed.upcoming.updated_at.map_or(0, |updated| updated.as_second());
    assert!(upcoming.contains(&format!("SEQUENCE:{sequence}")));

    // A link PHP's FILTER_VALIDATE_URL refuses leaves the property empty.
    assert!(event_block(&body, &feed.elsewhere).contains("\r\nURL:\r\n"));

    let cancelled = event_block(&body, &feed.recently_cancelled);
    assert!(cancelled.contains("SUMMARY:Abgesagt\r\n"));
    assert!(cancelled.contains("STATUS:CANCELLED\r\n"));
    assert!(body.starts_with(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//EINUNDZWANZIG//Portal//DE\r\nNAME:Einundzwanzig\r\n"
    ));
    assert!(body.ends_with("END:VEVENT\r\nEND:VCALENDAR"));

    Ok(())
}

fn event_block<'a>(body: &'a str, event: &MeetupEvent) -> &'a str {
    let start = body.find(&uid(event)).expect("event in feed");
    let end = start + body[start..].find("END:VEVENT").expect("event end");
    &body[start..end]
}

#[laravel::test]
async fn local_times_carry_their_zone_with_its_transitions(app: Application) -> laravel::Result<()> {
    let feed = feed().await?;

    let body = unfolded(
        &app.get("/stream-calendar?timezone=Europe/Berlin")
            .await
            .assert_ok()
            .text(),
    );

    assert!(event_block(&body, &feed.upcoming).contains("DTSTART;TZID=Europe/Berlin:20990601T190000\r\n"));
    assert!(body.contains("BEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\n"));
    assert!(body.contains(
        "BEGIN:DAYLIGHT\r\nDTSTART:20990329T020000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nEND:DAYLIGHT"
    ));
    assert!(body.contains("BEGIN:VTIMEZONE\r\nTZID:UTC\r\nBEGIN:STANDARD\r\n"));

    Ok(())
}

/// PHP floors the hours of a negative offset, so Newfoundland's -03:30 is written `-0430`.
#[laravel::test]
async fn negative_half_hour_offsets_are_written_as_php_writes_them(app: Application) -> laravel::Result<()> {
    feed().await?;

    let body = unfolded(
        &app.get("/stream-calendar?timezone=America/St_Johns")
            .await
            .assert_ok()
            .text(),
    );

    assert!(body.contains("TZOFFSETTO:-0430\r\n"), "{body}");
    assert!(body.contains("TZOFFSETTO:-0330\r\n"), "{body}");

    let body = app.get("/stream-calendar?timezone=US/Eastern").await.assert_ok().text();
    assert!(!body.contains("US/Eastern"), "PHP lists no aliases");

    Ok(())
}

#[laravel::test]
async fn a_country_narrows_the_feed_and_an_unknown_one_is_named(app: Application) -> laravel::Result<()> {
    let feed = feed().await?;

    let body = app
        .get("/stream-calendar?country=%20DE%20&language=de")
        .await
        .assert_ok()
        .text();
    assert!(body.contains(&uid(&feed.upcoming)));
    assert!(!body.contains(&uid(&feed.elsewhere)));
    assert!(body.contains("X-WR-CALNAME:Einundzwanzig\r\n"));

    let body = app
        .get("/de/meetup/stream-calendar?country=x%3Cy%3E1234567890&language=en")
        .await
        .assert_ok()
        .text();
    assert!(
        body.contains("X-WR-CALNAME:Twenty-one (unknown country: xy123456)\r\n"),
        "{body}"
    );
    assert!(!body.contains("BEGIN:VEVENT"));

    Ok(())
}

#[laravel::test]
async fn one_meetup_or_a_list_of_meetups_narrow_the_feed(app: Application) -> laravel::Result<()> {
    let feed = feed().await?;

    for query in [format!("meetup={}", feed.meetup.id), format!("my[]={}", feed.meetup.id)] {
        let body = app.get(format!("/stream-calendar?{query}")).await.assert_ok().text();
        assert!(body.contains(&uid(&feed.upcoming)), "{query}");
        assert!(!body.contains(&uid(&feed.elsewhere)), "{query}");
    }

    Ok(())
}

#[laravel::test]
async fn invalid_meetup_filters_send_the_client_back(app: Application) -> laravel::Result<()> {
    let origin = laravel::config().app.url.trim_end_matches('/').to_owned();

    for query in ["meetup=abc", "meetup=", "meetup=01", "my[]=", "my=1", "my[]=1&my[]=x"] {
        app.get(format!("/stream-calendar?{query}"))
            .await
            .assert_status(302)
            .assert_header("location", origin.as_str());
    }
    let page = format!("{origin}/de/meetups?page=2");
    app.get("/stream-calendar?meetup=abc")
        .header("referer", page.as_str())
        .await
        .assert_status(302)
        .assert_header("location", page.as_str());
    // The PHP app followed any referer; a page on another site is not a way back here.
    for referer in ["https://elsewhere.example/page", "//elsewhere.example/page"] {
        app.get("/stream-calendar?meetup=abc")
            .header("referer", referer)
            .await
            .assert_status(302)
            .assert_header("location", origin.as_str());
    }

    app.get("/stream-calendar?meetup=999999").await.assert_not_found();
    // The framework's `ModelNotFound` (owner decision B1 WP3).
    app.get("/stream-calendar?meetup=999999")
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": "No query results for model `Meetup`." }));

    // The errors are flashed as Laravel flashes them, for the page the client returns to.
    app.get("/stream-calendar?meetup=").await.assert_invalid(&["meetup"]);
    app.get("/stream-calendar?meetup=abc")
        .await
        .assert_invalid(&["meetup"])
        .assert_valid(&["my"]);
    app.get("/stream-calendar?my=1").await.assert_invalid(&["my"]);
    app.get("/stream-calendar?my[]=1&my[]=x")
        .await
        .assert_invalid(&["my.1"])
        .assert_valid(&["my.0"]);

    Ok(())
}

/// The PHP app's `DownloadMeetupCalendarTest` (issue #165): the URL is the first entry of `links`,
/// not the deprecated `link` column.
#[laravel::test]
async fn the_url_is_the_first_of_the_links(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let event = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(7.days()),
        links: serde_json::json!([{ "url": "https://first.example/event" }, { "url": "https://second.example" }]),
    })
    .await?;

    let body = unfolded(&app.get("/stream-calendar").await.assert_ok().text());
    let block = event_block(&body, &event);
    assert!(block.contains("URL:https://first.example/event"), "{block}");
    assert!(!body.contains("second.example"));

    Ok(())
}

/// A row from before `links` that the backfill never reached: only the old column is set, written
/// past the model, whose mirror would fill `links` back in.
#[laravel::test]
async fn a_row_with_only_the_old_link_keeps_its_url(app: Application) -> laravel::Result<()> {
    use laravel::db::{self, col, values};

    let meetup = Meetup::factory().create().await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup, start: laravel::now().plus(7.days()) }).await?;
    db::table("meetup_events")
        .filter(col("id").eq(event.id))
        .update(values! { link: "https://legacy.example", links: db::raw!("null") })
        .await?;

    let body = unfolded(&app.get("/stream-calendar").await.assert_ok().text());
    assert!(
        event_block(&body, &event).contains("URL:https://legacy.example"),
        "{body}"
    );

    Ok(())
}
