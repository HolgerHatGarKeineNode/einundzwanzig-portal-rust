use app::models::{ApiChange, City, Country, Meetup, MeetupEvent, Tag, User};
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::Value;

/// A meetup in Germany led by `leader`, and the leader in Berlin's timezone.
async fn led_meetup(code: &str) -> laravel::Result<(User, Meetup)> {
    let country = create!(Country::factory() { code: code }).await?;
    let city = create!(City::factory() { country: &country }).await?;
    let meetup = create!(Meetup::factory() { city: &city, slug: "franken" }).await?;
    let leader = create!(User::factory() { timezone: "Europe/Berlin" }).await?;
    meetup.leaders().attach(&leader).await?;
    Ok((leader, meetup))
}

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

/// The JSON body an Inertia `useForm` submit sends.
fn inertia(request: TestRequest, body: Value) -> TestRequest {
    request
        .header("x-inertia", "true")
        .header("content-type", "application/json")
        .body(body.to_string())
}

fn single_event() -> Value {
    json!({
        "startDate": "2030-07-01",
        "startTime": "19:00",
        "endTime": "01:30",
        "title": "Sommerabend",
        "location": "Biergarten",
        "description": "Wir treffen uns draußen.",
        "links": [{ "url": "https://a.example", "label": "A" }, { "url": null, "label": "dropped" }],
        "tagIds": [],
        "osmPlace": {},
        "seriesMode": false,
    })
}

#[laravel::test]
async fn the_form_is_for_who_may_edit_the_meetup(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let path = format!("/de/meetup/{}/events/create", meetup.id);

    app.get(&path).await.assert_redirect_to(app_url("login"));
    app.get(&path)
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();
    app.get(format!("/xx/meetup/{}/events/create", meetup.id))
        .acting_as(&leader)
        .await
        .assert_not_found();

    app.get(&path)
        .acting_as(&leader)
        .await
        .assert_inertia()
        .component("Meetups/EventForm")
        .equals("meetup.name", meetup.name.clone())
        .equals("event", Value::Null)
        .equals("form.startTime", "19:00")
        .equals("form.recurrenceType", "weekly")
        .equals("form.links", json!([{ "url": null, "label": null }]))
        .equals("tagsRequired", false)
        .equals("timezone", "Europe/Berlin")
        .equals("urls.submit", app_url(&format!("de/meetup/{}/events", meetup.id)))
        .missing("previewDates");

    Ok(())
}

#[laravel::test]
async fn a_leader_creates_one_event_in_their_own_timezone(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;

    inertia(app.post(format!("/de/meetup/{}/events", meetup.id)), single_event())
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url("de/meetup/franken"))
        .assert_session_has("status", "Event erfolgreich erstellt!");

    let event = MeetupEvent::query().first().await?.unwrap();
    // 19:00 in Berlin's summer time is 17:00 UTC; an end before the start runs past midnight.
    assert_eq!(event.start.to_string(), "2030-07-01T17:00:00Z");
    assert_eq!(event.end.unwrap().to_string(), "2030-07-01T23:30:00Z");
    assert_eq!(event.links, Some(json!([{ "url": "https://a.example", "label": "A" }])));
    assert_eq!(event.created_by, Some(leader.id));
    assert_eq!(event.attendees, Some(json!([])));
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("meetup-event"))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn the_form_reports_its_rules_back(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("cz").await?;
    let mut body = single_event();
    body["description"] = Value::Null;
    body["location"] = Value::Null;
    body["endTime"] = json!("25:00");

    inertia(app.post(format!("/cz/meetup/{}/events", meetup.id)), body)
        .acting_as(&leader)
        .await
        .assert_redirect()
        .assert_invalid(&["description", "location", "endTime", "tagIds"])
        .assert_valid(&["startDate", "title"])
        .assert_invalid_messages(&[
            ("location", "Gib entweder einen Ort als Text ein"),
            ("tagIds", "Bitte wähle mindestens einen Tag."),
        ]);

    assert_eq!(MeetupEvent::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_series_lays_out_every_date_on_the_wall_clock(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let tag = create!(Tag::factory() { kind: "meetup_event" }).await?;
    let mut body = single_event();
    body["seriesMode"] = json!(true);
    body["startDate"] = json!("2030-10-14");
    body["endDate"] = json!("2030-11-04");
    body["recurrenceType"] = json!("weekly");
    body["tagIds"] = json!([tag.id, 999_999]);

    let preview = app
        .get(format!(
            "/de/meetup/{}/events/create?startDate=2030-10-14&startTime=19:00&endDate=2030-11-04&recurrenceType=weekly",
            meetup.id
        ))
        .acting_as(&leader)
        .await
        .assert_inertia();
    preview
        .reload_only(&["previewDates"])
        .await
        .has_count("previewDates", 4)
        .equals("previewDates.3", json!({ "formatted": "2030-11-04", "time": "19:00" }));

    inertia(app.post(format!("/de/meetup/{}/events", meetup.id)), body)
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url("de/meetup/franken"))
        .assert_session_has("status", "4 Events erfolgreich erstellt!");

    let events = MeetupEvent::query().order_by(MeetupEvent::start).get().await?;
    let starts: Vec<_> = events.iter().map(|event| event.start.to_string()).collect();
    // Berlin leaves summer time on 2030-10-27: the series stays at 19:00 local time.
    assert_eq!(
        starts,
        [
            "2030-10-14T17:00:00Z",
            "2030-10-21T17:00:00Z",
            "2030-10-28T18:00:00Z",
            "2030-11-04T18:00:00Z"
        ]
    );
    assert!(events.iter().all(|event| event.recurrence_group.is_some()
        && event.recurrence_group == events[0].recurrence_group
        && event.recurrence_interval == Some(1)));
    for event in &events {
        let tags = event.tags().query().get().await?;
        assert_eq!(tags.iter().map(|tag| tag.id).collect::<Vec<_>>(), [tag.id]);
    }

    Ok(())
}

#[laravel::test]
async fn editing_changes_this_date_only_and_never_another_meetups(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let event = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: "2030-07-01T17:00:00Z".parse::<laravel::time::Timestamp>()?,
        title: "Alt",
        osm_type: "node",
        osm_id: 42_i64,
    })
    .await?;
    let foreign = MeetupEvent::factory().create().await?;

    app.get(format!("/de/meetup/{}/events/{}/edit", meetup.id, event.id))
        .acting_as(&leader)
        .await
        .assert_inertia()
        .equals("event.id", event.id)
        .equals("form.startDate", "2030-07-01")
        .equals("form.startTime", "19:00")
        .equals("form.title", "Alt")
        .equals("form.osmPlace.osm_id", 42)
        .equals("needsOsmHint", false);

    app.get(format!("/de/meetup/{}/events/{}/edit", meetup.id, foreign.id))
        .acting_as(&leader)
        .await
        .assert_not_found();
    // The framework's `ModelNotFound` (owner decision B1 WP3).
    app.get(format!("/de/meetup/{}/events/{}/edit", meetup.id, foreign.id))
        .acting_as(&leader)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_exact_json(json!({
            "message": format!("No query results for model `MeetupEvent` with the key `{}`.", foreign.id)
        }));

    let mut body = single_event();
    body["osmPlace"] = json!({ "osm_type": "node", "osm_id": 42 });
    inertia(app.put(format!("/de/meetup/{}/events/{}", meetup.id, event.id)), body)
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url("de/meetup/franken"))
        .assert_session_has("status", "Event erfolgreich aktualisiert!");

    let event = MeetupEvent::find(event.id).await?.unwrap();
    assert_eq!(event.title.as_deref(), Some("Sommerabend"));
    assert_eq!(event.osm_id, Some(42));
    let change = ApiChange::query()
        .filter(ApiChange::resource.eq("meetup-event"))
        .first()
        .await?
        .unwrap();
    assert_eq!(change.action, "updated");

    Ok(())
}

#[laravel::test]
async fn an_event_is_cancelled_taken_back_and_deleted(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup }).await?;
    let base = format!("/de/meetup/{}/events/{}", meetup.id, event.id);

    app.post(format!("{base}/cancellation"))
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();

    app.post(format!("{base}/cancellation"))
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url(&format!("{base}/edit")[1..]))
        .assert_session_has("status", "Event abgesagt. Abonnenten des Kalenders werden informiert.");
    let cancelled = MeetupEvent::find(event.id).await?.unwrap();
    assert!(cancelled.cancelled_at.is_some());

    app.delete(format!("{base}/cancellation"))
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url(&format!("{base}/edit")[1..]));
    let reinstated = MeetupEvent::find(event.id).await?.unwrap();
    assert!(reinstated.cancelled_at.is_none());
    assert!(reinstated.calendar_sequence_offset > cancelled.calendar_sequence_offset);

    app.delete(&base)
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url("de/meetup/franken"))
        .assert_session_has("status", "Event erfolgreich gelöscht!");
    assert!(MeetupEvent::find(event.id).await?.is_none());
    let deleted = ApiChange::query()
        .filter(ApiChange::action.eq("deleted"))
        .first()
        .await?
        .unwrap();
    assert_eq!(deleted.payload["data"], Value::Null);
    assert_eq!(deleted.payload["previous"], json!({ "meetup_id": meetup.id }));

    Ok(())
}

#[laravel::test]
async fn a_stranger_neither_adds_changes_nor_deletes_dates(app: Application) -> laravel::Result<()> {
    let (_leader, meetup) = led_meetup("de").await?;
    let stranger = User::factory().create().await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup, title: "Alt" }).await?;
    let base = format!("/de/meetup/{}/events", meetup.id);

    inertia(app.post(&base), single_event())
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    inertia(app.put(format!("{base}/{}", event.id)), single_event())
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    app.delete(format!("{base}/{}", event.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    app.delete(format!("{base}/{}/cancellation", event.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    assert_eq!(MeetupEvent::query().count().await?, 1);
    assert_eq!(
        MeetupEvent::find(event.id).await?.unwrap().title.as_deref(),
        Some("Alt")
    );
    assert_eq!(ApiChange::query().count().await?, 0);

    Ok(())
}

/// A URL of exactly `length` characters.
fn url_of_length(length: usize) -> String {
    let prefix = "https://example.com/";
    format!("{prefix}{}", "a".repeat(length - prefix.len()))
}

/// The PHP app's event form (fd926e8): a link URL takes the 2048 of the widened columns.
#[laravel::test]
async fn a_link_takes_2048_characters_when_created_or_edited(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup }).await?;
    let store = format!("/de/meetup/{}/events", meetup.id);
    let update = format!("/de/meetup/{}/events/{}", meetup.id, event.id);
    let with_link = |length: usize| {
        let mut body = single_event();
        body["links"] = json!([{ "url": url_of_length(length), "label": "Lang" }]);
        body
    };

    for request in [app.post(&store), app.put(&update)] {
        inertia(request, with_link(2049))
            .acting_as(&leader)
            .await
            .assert_invalid(&["links.0.url"]);
    }
    inertia(app.post(&store), with_link(2048))
        .acting_as(&leader)
        .await
        .assert_session_has("status", "Event erfolgreich erstellt!");
    inertia(app.put(&update), with_link(2048))
        .acting_as(&leader)
        .await
        .assert_session_has("status", "Event erfolgreich aktualisiert!");
    let saved = MeetupEvent::query().get().await?;
    assert_eq!(saved.len(), 2);
    for event in saved {
        assert_eq!(
            event.links,
            Some(json!([{ "url": url_of_length(2048), "label": "Lang" }]))
        );
    }

    Ok(())
}

#[laravel::test]
async fn an_impossible_start_time_is_refused_and_a_skipped_hour_moves_forward(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;

    // The preview reads the time unchecked from the query; it crashed on an hour past 23.
    app.get(format!(
        "/de/meetup/{}/events/create?startDate=2030-10-14&startTime=25:00&endDate=2030-11-04&recurrenceType=weekly",
        meetup.id
    ))
    .acting_as(&leader)
    .await
    .assert_inertia()
    .reload_only(&["previewDates"])
    .await
    .has_count("previewDates", 0);

    // The PHP app failed with a 500 (P8 repair).
    let mut body = single_event();
    body["startTime"] = json!("25:00");
    inertia(app.post(format!("/de/meetup/{}/events", meetup.id)), body)
        .acting_as(&leader)
        .await
        .assert_redirect()
        .assert_invalid(&["startTime"])
        .assert_invalid_messages(&[("startTime", "H:i")]);
    assert_eq!(MeetupEvent::query().count().await?, 0);

    // The `date` rule takes a month and day without leading zeros. Berlin skips 02:00 to 03:00 on
    // 2027-03-28, and like Carbon the save reads 02:30 as 03:30 summer time.
    let mut body = single_event();
    body["startDate"] = json!("2027-3-28");
    body["startTime"] = json!("02:30");
    body["endTime"] = Value::Null;
    inertia(app.post(format!("/de/meetup/{}/events", meetup.id)), body)
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url("de/meetup/franken"));
    let event = MeetupEvent::query().first().await?.unwrap();
    assert_eq!(event.start.to_string(), "2027-03-28T01:30:00Z");

    Ok(())
}

#[laravel::test]
async fn a_date_from_2100_on_is_refused(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let store = format!("/de/meetup/{}/events", meetup.id);

    // The clock ends near 9999-12-30T22:00Z, so these dates failed with a 500 (P8 repair).
    for time in ["22:00", "23:00"] {
        let mut body = single_event();
        body["startDate"] = json!("9999-12-31");
        body["startTime"] = json!(time);
        inertia(app.post(&store), body)
            .acting_as(&leader)
            .await
            .assert_redirect()
            .assert_invalid(&["startDate"])
            .assert_invalid_messages(&[("startDate", "2100-01-01")]);
    }
    let mut body = single_event();
    body["seriesMode"] = json!(true);
    body["endDate"] = json!("9999-12-31");
    body["recurrenceType"] = json!("monthly");
    inertia(app.post(&store), body)
        .acting_as(&leader)
        .await
        .assert_redirect()
        .assert_invalid(&["endDate"])
        .assert_invalid_messages(&[("endDate", "2100-01-01")]);
    assert_eq!(MeetupEvent::query().count().await?, 0);

    let mut body = single_event();
    body["startDate"] = json!("2099-12-31");
    body["startTime"] = json!("23:00");
    inertia(app.post(&store), body)
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url("de/meetup/franken"));
    let event = MeetupEvent::query().first().await?.unwrap();
    assert_eq!(event.start.to_string(), "2099-12-31T22:00:00Z");
    assert_eq!(
        event.end.map(|end| end.to_string()).as_deref(),
        Some("2100-01-01T00:30:00Z")
    );

    Ok(())
}

#[laravel::test]
async fn a_series_takes_only_a_recurrence_the_form_offers(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let series = |kind: &str| {
        let mut body = single_event();
        body["seriesMode"] = json!(true);
        body["endDate"] = json!("2030-07-29");
        body["recurrenceType"] = json!(kind);
        body
    };

    // An unknown value passed `required` and created nothing while reporting success (P8 repair).
    for kind in ["fortnightly", "daily"] {
        inertia(app.post(format!("/de/meetup/{}/events", meetup.id)), series(kind))
            .acting_as(&leader)
            .await
            .assert_redirect()
            .assert_invalid(&["recurrenceType"]);
    }
    assert_eq!(MeetupEvent::query().count().await?, 0);

    inertia(app.post(format!("/de/meetup/{}/events", meetup.id)), series("weekly"))
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url("de/meetup/franken"))
        .assert_session_has("status", "5 Events erfolgreich erstellt!");
    assert_eq!(MeetupEvent::query().count().await?, 5);

    Ok(())
}

#[laravel::test]
async fn a_series_of_one_date_reports_it_in_the_singular(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let mut body = single_event();
    body["seriesMode"] = json!(true);
    body["endDate"] = json!("2030-07-02");
    body["recurrenceType"] = json!("weekly");

    inertia(app.post(format!("/de/meetup/{}/events", meetup.id)), body)
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url("de/meetup/franken"))
        .assert_session_has("status", "1 Event erfolgreich erstellt!");
    assert_eq!(MeetupEvent::query().count().await?, 1);

    Ok(())
}
