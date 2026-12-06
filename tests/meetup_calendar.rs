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
    // DTSTAMP is in UTC (`Z`), which needs no VTIMEZONE (owner decision B1, P9 WP4).
    assert!(!body.contains("TZID:UTC"), "{body}");
    assert_valid_ics(&body);

    let body = unfolded(&app.get("/stream-calendar?timezone=UTC").await.assert_ok().text());
    assert!(!body.contains("BEGIN:VTIMEZONE"), "{body}");
    assert_valid_ics(&body);

    Ok(())
}

/// Newfoundland's -03:30 and -02:30 are written as they are; the PHP app floored the hours of a
/// negative offset to `-0430` and `-0330`, an hour off (owner decision B1, P9 WP4).
#[laravel::test]
async fn negative_half_hour_offsets_are_written_exactly(app: Application) -> laravel::Result<()> {
    feed().await?;

    let body = unfolded(
        &app.get("/stream-calendar?timezone=America/St_Johns")
            .await
            .assert_ok()
            .text(),
    );

    assert!(body.contains("TZOFFSETTO:-0330\r\n"), "{body}");
    assert!(body.contains("TZOFFSETTO:-0230\r\n"), "{body}");
    assert!(!body.contains("-0430"), "{body}");
    assert_valid_ics(&body);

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

/// Events on both sides of the daylight saving changes of Europe/Berlin and America/St_Johns,
/// each with its UTC start and end. The last two of each zone start in the hour the autumn change
/// repeats: the first at its first pass, the second at its second.
async fn events_around_dst() -> laravel::Result<Vec<(MeetupEvent, &'static str, &'static str)>> {
    let meetup = Meetup::factory().create().await?;
    let mut events = Vec::new();
    for (start, end) in [
        ("2099-03-29T00:30:00Z", "2099-03-29T02:30:00Z"),
        ("2099-03-29T01:30:00Z", "2099-03-29T03:30:00Z"),
        ("2099-10-25T00:30:00Z", "2099-10-25T01:30:00Z"),
        ("2099-10-25T01:30:00Z", "2099-10-25T03:30:00Z"),
        ("2099-01-15T22:30:00Z", "2099-01-16T00:30:00Z"),
        ("2099-07-15T21:30:00Z", "2099-07-15T23:30:00Z"),
        ("2099-11-01T04:00:00Z", "2099-11-01T04:45:00Z"),
        ("2099-11-01T05:00:00Z", "2099-11-01T07:00:00Z"),
    ] {
        let event = create!(MeetupEvent::factory() {
            meetup: &meetup,
            start: start.parse::<Timestamp>()?,
            end: end.parse::<Timestamp>()?,
        })
        .await?;
        events.push((event, start, end));
    }

    Ok(events)
}

/// Every DTSTART and DTEND means its event's instant when a calendar app reads it with the feed's
/// own VTIMEZONE, around the changes too (owner decision B1, P9 WP4). A local time the autumn
/// change repeats means its first pass (RFC 5545 3.3.5), so the second pass is written in UTC.
#[laravel::test]
async fn every_time_resolves_to_its_instant_around_dst_changes(app: Application) -> laravel::Result<()> {
    let events = events_around_dst().await?;

    for zone in [
        "Europe/Berlin",
        "America/St_Johns",
        "America/New_York",
        "Asia/Kolkata",
        "UTC",
    ] {
        let body = unfolded(
            &app.get(format!("/stream-calendar?timezone={zone}"))
                .await
                .assert_ok()
                .text(),
        );
        assert_valid_ics(&body);
        let times = resolved_times(&body);
        for (event, start, end) in &events {
            let id = uid(event);
            let expected = (start.parse::<Timestamp>()?, Some(end.parse::<Timestamp>()?));
            assert_eq!(times.get(&id), Some(&expected), "{zone} {id}");
        }
    }

    let body = unfolded(
        &app.get("/stream-calendar?timezone=Europe/Berlin")
            .await
            .assert_ok()
            .text(),
    );
    assert!(event_block(&body, &events[2].0).contains("DTSTART;TZID=Europe/Berlin:20991025T023000\r\n"));
    assert!(event_block(&body, &events[3].0).contains("DTSTART:20991025T013000Z\r\n"));
    assert!(event_block(&body, &events[3].0).contains("DTEND;TZID=Europe/Berlin:20991025T043000\r\n"));
    // The UID stays what subscribers already hold.
    assert!(body.contains(&format!("UID:meetup-event-{}@einundzwanzig.space\r\n", events[3].0.id)));

    Ok(())
}

/// The RFC 5545 rules a calendar app relies on: CRLF lines of at most 75 octets, balanced
/// components, a VTIMEZONE for each TZID in use and for no other, offsets as `+HHMM` or
/// `+HHMMSS` and never `-0000`, and UID, DTSTAMP and DTSTART on every event. Takes the unfolded
/// body; folding is checked on the raw one in `the_feed_lists_upcoming_and_recently_cancelled_events`.
fn assert_valid_ics(body: &str) {
    assert!(
        !body.replace("\r\n", "").contains(['\r', '\n']),
        "a bare line break:\n{body}"
    );

    let mut open: Vec<&str> = Vec::new();
    let (mut used, mut defined) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    let mut event_properties: Vec<&str> = Vec::new();
    for line in body.split("\r\n") {
        let (head, value) = line.split_once(':').unwrap_or_else(|| panic!("no value in {line:?}"));
        let mut parts = head.split(';');
        let name = parts.next().unwrap_or_default();
        for parameter in parts {
            if let Some(zone) = parameter.strip_prefix("TZID=") {
                used.insert(zone.to_owned());
            }
        }
        match name {
            "BEGIN" => {
                open.push(value);
                if value == "VEVENT" {
                    event_properties.clear();
                }
            }
            "END" => {
                assert_eq!(open.pop(), Some(value), "unbalanced END:{value}");
                if value == "VEVENT" {
                    for required in ["UID", "DTSTAMP", "DTSTART"] {
                        assert!(event_properties.contains(&required), "an event without {required}");
                    }
                }
            }
            "TZID" if open.last() == Some(&"VTIMEZONE") => {
                defined.insert(value.to_owned());
            }
            "TZOFFSETFROM" | "TZOFFSETTO" => {
                let digits = &value[1.min(value.len())..];
                assert!(
                    value.starts_with(['+', '-'])
                        && matches!(digits.len(), 4 | 6)
                        && digits.bytes().all(|byte| byte.is_ascii_digit())
                        && digits.as_bytes()[2] < b'6'
                        && !(value.starts_with('-') && digits.bytes().all(|byte| byte == b'0')),
                    "{line}"
                );
            }
            _ => {}
        }
        if open.last() == Some(&"VEVENT") {
            event_properties.push(name);
        }
    }
    assert!(open.is_empty(), "unclosed {open:?}");
    assert_eq!(used, defined, "TZIDs in use and VTIMEZONEs differ");
}

/// Each event's DTSTART and DTEND by UID, resolved to UTC the way a calendar app resolves them:
/// a UTC time as it is, a local time through the observances of its VTIMEZONE, at the first
/// instant that reads that way.
fn resolved_times(body: &str) -> std::collections::HashMap<String, (Timestamp, Option<Timestamp>)> {
    use laravel::time::SignedDuration;
    use laravel::time::civil::DateTime;
    use laravel::time::tz::TimeZone;

    let local = |text: &str| DateTime::strptime("%Y%m%dT%H%M%S", text).unwrap();
    let as_utc = |at: DateTime| at.to_zoned_datetime(TimeZone::UTC).unwrap().timestamp();
    let offset = |text: &str| {
        let sign = if text.starts_with('-') { -1 } else { 1 };
        let number = |range: std::ops::Range<usize>| text.get(range).map_or(0, |part| part.parse::<i64>().unwrap());
        sign * (number(1..3) * 3600 + number(3..5) * 60 + number(5..7))
    };

    // Per zone: (onset in UTC, offset after it), in order.
    let mut zones: std::collections::HashMap<String, Vec<(Timestamp, i64)>> = Default::default();
    let mut zone = String::new();
    let mut onset = (String::new(), String::new(), String::new());
    for line in body.split("\r\n") {
        let (head, value) = line.split_once(':').unwrap();
        match head {
            "TZID" => zone = value.to_owned(),
            "DTSTART" if !value.ends_with('Z') => onset.0 = value.to_owned(),
            "TZOFFSETFROM" => onset.1 = value.to_owned(),
            "TZOFFSETTO" => onset.2 = value.to_owned(),
            "END" if value == "STANDARD" || value == "DAYLIGHT" => {
                let at = as_utc(local(&onset.0)) - SignedDuration::from_secs(offset(&onset.1));
                zones.entry(zone.clone()).or_default().push((at, offset(&onset.2)));
            }
            _ => {}
        }
    }
    for observances in zones.values_mut() {
        observances.sort();
    }

    let resolve = |head: &str, value: &str| -> Timestamp {
        if let Some(utc) = value.strip_suffix('Z') {
            return as_utc(local(utc));
        }
        let zone = head.split_once(";TZID=").map(|(_, zone)| zone).unwrap();
        let observances = &zones[zone];
        let wall = as_utc(local(value));
        observances
            .iter()
            .enumerate()
            .map(|(index, (from, seconds))| (index, *from, wall - SignedDuration::from_secs(*seconds)))
            .filter(|(index, from, at)| *from <= *at && observances.get(index + 1).is_none_or(|(next, _)| *at < *next))
            .map(|(_, _, at)| at)
            .min()
            .unwrap_or_else(|| panic!("{value} in {zone} matches no observance"))
    };

    let mut times = std::collections::HashMap::new();
    let mut current: Option<(String, Option<Timestamp>, Option<Timestamp>)> = None;
    for line in body.split("\r\n") {
        let (head, value) = line.split_once(':').unwrap();
        match (head.split(';').next().unwrap(), &mut current) {
            ("BEGIN", _) if value == "VEVENT" => current = Some((String::new(), None, None)),
            ("UID", Some(event)) => event.0 = format!("UID:{value}"),
            ("DTSTART", Some(event)) => event.1 = Some(resolve(head, value)),
            ("DTEND", Some(event)) => event.2 = Some(resolve(head, value)),
            ("END", Some(_)) if value == "VEVENT" => {
                let (uid, start, end) = current.take().unwrap();
                times.insert(uid, (start.unwrap(), end));
            }
            _ => {}
        }
    }

    times
}
