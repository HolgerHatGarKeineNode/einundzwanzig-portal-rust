use app::models::{ApiChange, Meetup, MeetupEvent, PersonalAccessToken, User, WebhookDelivery, WebhookSubscription};
use laravel::http::client;
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

/// A user, the bearer header value of a fresh token of theirs.
async fn token(user: &User) -> laravel::Result<String> {
    // `token` is unique, and a test may ask for several tokens of one user.
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

/// A meetup led by `leader`.
async fn led_by(leader: &User) -> laravel::Result<Meetup> {
    let meetup = Meetup::factory().create().await?;
    meetup.leaders().attach(leader).await?;
    Ok(meetup)
}

#[laravel::test]
async fn a_leader_creates_an_event_in_the_php_shape(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;

    let response = app
        .post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({
            "meetup_id": meetup.id,
            "start": "2030-05-14 19:00:00",
            "end": "2030-05-14T21:30:00Z",
            "title": "  Stammtisch \t im   Biergarten ",
            "location": "",
            "osm_type": "node",
            "osm_id": "123",
            "osm_lat": "48.1",
            "description": "  Bring friends.  ",
            "links": [{ "url": " https://a.example ", "label": "A" }, { "url": "https://b.example", "label": " " }],
        }))
        .await;

    response.assert_created().assert_json(json!({
        "data": {
            "meetup_id": meetup.id,
            "title": "Stammtisch im Biergarten",
            "start": "2030-05-14T19:00:00.000000Z",
            "end": "2030-05-14T21:30:00.000000Z",
            "start_iso": "2030-05-14T19:00:00+00:00",
            "location": null,
            "osm_type": "node",
            "osm_id": 123,
            "osm_lat": "48.1000000",
            "osm_lon": null,
            "description": "Bring friends.",
            "link": "https://a.example",
            "links": [{ "url": "https://a.example", "label": "A" }, { "url": "https://b.example", "label": null }],
            "tags": [],
            "recurrence_type": null,
            "recurrence_interval": 1,
            "created_by": leader.id,
        }
    }));

    let id = response.json()["data"]["id"].as_i64().unwrap();
    let event = MeetupEvent::find(id).await?.unwrap();
    assert_eq!(
        event.links,
        Some(json!([{ "url": "https://a.example", "label": "A" }, { "url": "https://b.example" }]))
    );
    assert_eq!(event.attendees, None);

    let changes = ApiChange::query()
        .filter(ApiChange::resource.eq("meetup-event"))
        .get()
        .await?;
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].user_id, Some(leader.id));
    assert_eq!(changes[0].payload["sequence"], json!(changes[0].id));
    assert_eq!(changes[0].payload["data"]["title"], "Stammtisch im Biergarten");

    // A future event makes the meetup active, and that is recorded as a meetup change.
    let meetup = Meetup::find(meetup.id).await?.unwrap();
    assert!(meetup.is_active);
    assert!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("meetup"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn a_recurrence_with_an_end_date_creates_the_whole_series(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;

    let response = app
        .post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({
            "meetup_id": meetup.id,
            "start": "2030-05-14 19:00",
            "end": "2030-05-14 21:00",
            "recurrence_type": "weekly",
            "recurrence_end_date": "2030-06-04",
        }))
        .await;

    response.assert_created();
    let data = response.json()["data"].as_array().unwrap().clone();
    let starts: Vec<_> = data
        .iter()
        .map(|event| event["start"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        starts,
        [
            "2030-05-14T19:00:00.000000Z",
            "2030-05-21T19:00:00.000000Z",
            "2030-05-28T19:00:00.000000Z"
        ]
    );
    assert_eq!(data[2]["end"], "2030-05-28T21:00:00.000000Z");
    assert_eq!(data[0]["recurrence_end_date"], "2030-06-04T00:00:00.000000Z");
    assert!(data[0].get("tags").is_none());

    let events = MeetupEvent::query()
        .filter(MeetupEvent::meetup_id.eq(meetup.id))
        .get()
        .await?;
    assert_eq!(events.len(), 3);
    assert!(
        events
            .iter()
            .all(|event| event.recurrence_group == events[0].recurrence_group && event.recurrence_group.is_some())
    );
    // Without `link` or `links` the series no longer writes the old column, so the model's mirror
    // leaves `links` null (issue #165).
    assert!(
        events
            .iter()
            .all(|event| event.attendees == Some(json!([])) && event.links.is_none())
    );
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("meetup-event"))
            .count()
            .await?,
        3
    );
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("meetup"))
            .count()
            .await?,
        1
    );

    Ok(())
}

/// Owner decision B1 (P9 WP4): a month without the start's day takes its last day, and the next
/// month returns to the start's day. Carbon overflowed into March 3rd and stayed on the 3rd.
#[laravel::test]
async fn a_monthly_series_from_the_31st_keeps_to_the_month_end(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;

    let response = app
        .post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({
            "meetup_id": meetup.id,
            "start": "2030-01-31 19:00",
            "end": "2030-01-31 21:00",
            "recurrence_type": "monthly",
            "recurrence_end_date": "2030-06-01",
        }))
        .await;

    response.assert_created();
    let data = response.json()["data"].as_array().unwrap().clone();
    let starts: Vec<_> = data
        .iter()
        .map(|event| event["start"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        starts,
        [
            "2030-01-31T19:00:00.000000Z",
            "2030-02-28T19:00:00.000000Z",
            "2030-03-31T19:00:00.000000Z",
            "2030-04-30T19:00:00.000000Z",
            "2030-05-31T19:00:00.000000Z"
        ]
    );
    assert_eq!(data[1]["end"], "2030-02-28T21:00:00.000000Z");

    Ok(())
}

/// The PHP app's `MeetupEventSeriesTest` (issue #165): the series no longer copies the `link`
/// column but folds it into `links`, so a client that never moved to `links` gets its link on every
/// occurrence, in both columns.
#[laravel::test]
async fn a_series_sent_with_only_the_old_link_keeps_it_on_every_occurrence(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;

    app.post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({
            "meetup_id": meetup.id,
            "start": "2026-07-01 18:00:00",
            "link": "https://einundzwanzig.space",
            "recurrence_type": "weekly",
            "recurrence_end_date": "2026-07-15 18:00:00",
        }))
        .await
        .assert_created();

    let events = MeetupEvent::query()
        .filter(MeetupEvent::meetup_id.eq(meetup.id))
        .get()
        .await?;
    assert_eq!(events.len(), 3);
    for event in &events {
        assert_eq!(event.link.as_deref(), Some("https://einundzwanzig.space"));
        assert_eq!(event.links, Some(json!([{ "url": "https://einundzwanzig.space" }])));
    }

    Ok(())
}

/// `links` wins over `link` in a series, as the model's mirror lets it win on save.
#[laravel::test]
async fn a_series_takes_its_links_over_the_old_link(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;

    app.post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({
            "meetup_id": meetup.id,
            "start": "2026-07-01 18:00:00",
            "link": "https://ignored.example",
            "links": [{ "url": "https://first.example" }, { "url": "https://second.example" }],
            "recurrence_type": "weekly",
            "recurrence_end_date": "2026-07-08 18:00:00",
        }))
        .await
        .assert_created();

    let events = MeetupEvent::query()
        .filter(MeetupEvent::meetup_id.eq(meetup.id))
        .get()
        .await?;
    assert_eq!(events.len(), 2);
    for event in &events {
        assert_eq!(event.link.as_deref(), Some("https://first.example"));
        assert_eq!(
            event.links.as_ref().and_then(|links| links.as_array()).map(Vec::len),
            Some(2)
        );
    }

    Ok(())
}

#[laravel::test]
async fn store_reports_every_failed_rule_in_laravels_words(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;

    app.post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({
            "meetup_id": meetup.id,
            "start": "2030-05-14 19:00",
            "end": "2030-05-14 18:00",
            "osm_id": 5,
            "links": [{ "label": "no url" }],
        }))
        .await
        .assert_unprocessable()
        .assert_exact_json(json!({
            "message": "The end field must be a date after start. (and 2 more errors)",
            "errors": {
                "end": ["The end field must be a date after start."],
                "osm_type": ["The osm type field is required when osm id is present."],
                "links.0.url": ["The links.0.url field is required."],
            }
        }));

    app.post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({ "meetup_id": 999_999 }))
        .await
        .assert_unprocessable()
        .assert_exact_json(json!({
            "message": "The specified meetup does not exist. (and 1 more error)",
            "errors": {
                "meetup_id": ["The specified meetup does not exist."],
                "start": ["The start field is required."],
            }
        }));

    assert_eq!(MeetupEvent::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn strangers_and_guests_cannot_create_events(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let stranger = User::factory().create().await?;
    let body = json!({ "meetup_id": meetup.id, "start": "2030-05-14 19:00" });

    app.post("/api/meetup-events")
        .token(token(&stranger).await?)
        .json(body.clone())
        .await
        .assert_forbidden()
        .assert_exact_json(json!({ "message": "This action is unauthorized." }));

    app.post("/api/meetup-events")
        .json(body)
        .await
        .assert_unauthorized()
        .assert_exact_json(json!({ "message": "Unauthenticated." }));

    assert_eq!(MeetupEvent::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_leader_updates_only_the_fields_sent(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;
    let event = create!(MeetupEvent::factory() {
        meetup: &meetup,
        title: "Old",
        location: "Pub",
        links: json!([{ "url": "https://a.example" }, { "url": "https://b.example" }]),
        link: "https://a.example",
    })
    .await?;

    app.patch(format!("/api/meetup-events/{}", event.id))
        .token(token(&leader).await?)
        .json(json!({ "title": "  New   title ", "link": "https://c.example", "links": null }))
        .await
        .assert_ok()
        .assert_json(json!({
            "data": {
                "id": event.id,
                "title": "New title",
                "location": "Pub",
                "link": "https://c.example",
                "links": [{ "url": "https://c.example", "label": null }, { "url": "https://b.example", "label": null }],
                "tags": [],
            }
        }));

    let change = ApiChange::query()
        .filter(ApiChange::resource.eq("meetup-event"))
        .first()
        .await?
        .unwrap();
    assert_eq!(change.action, "updated");

    Ok(())
}

#[laravel::test]
async fn an_update_that_changes_nothing_records_nothing(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup, title: "Same" }).await?;

    app.patch(format!("/api/meetup-events/{}", event.id))
        .token(token(&leader).await?)
        .json(json!({ "title": "Same" }))
        .await
        .assert_ok();

    assert!(
        !ApiChange::query()
            .filter(ApiChange::resource.eq("meetup-event"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn update_validates_authorizes_and_binds(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup }).await?;
    let path = format!("/api/meetup-events/{}", event.id);

    app.patch(&path)
        .token(token(&leader).await?)
        .json(json!({ "start": null, "osm_lat": 91 }))
        .await
        .assert_unprocessable()
        .assert_exact_json(json!({
            "message": "The start field is required. (and 1 more error)",
            "errors": {
                "start": ["The start field is required."],
                "osm_lat": ["The osm lat field must be between -90 and 90."],
            }
        }));

    let other = Meetup::factory().create().await?;
    app.patch(&path)
        .token(token(&leader).await?)
        .json(json!({ "meetup_id": other.id }))
        .await
        .assert_forbidden();

    app.patch(&path)
        .token(token(&User::factory().create().await?).await?)
        .json(json!({ "title": "Mine now" }))
        .await
        .assert_forbidden();

    app.patch(&path)
        .json(json!({ "title": "x" }))
        .await
        .assert_unauthorized();

    app.patch("/api/meetup-events/999999")
        .token(token(&leader).await?)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": "No query results for model [App\\Models\\MeetupEvent] 999999" }));

    Ok(())
}

#[laravel::test]
async fn a_user_answers_an_rsvp_and_sees_the_counts_when_public(app: Application) -> laravel::Result<()> {
    let meetup = create!(Meetup::factory() { rsvp_enabled: true, attendees_public: true }).await?;
    let event = create!(MeetupEvent::factory() {
        meetup: &meetup,
        attendees: json!(["id_999|Hal"]),
    })
    .await?;
    let user = create!(User::factory() { name: "Satoshi" }).await?;
    let path = format!("/api/meetup-events/{}/rsvp", event.id);
    let bearer = token(&user).await?;

    app.post(&path)
        .token(bearer.clone())
        .json(json!({ "status": "attending" }))
        .await
        .assert_ok()
        .assert_exact_json(json!({
            "status": "attending",
            "attendees": 2,
            "might_attendees": 0,
            "attendee_names": ["Hal", "Satoshi"],
            "nostr_attendees": 0,
            "nostr_might_attendees": 0,
        }));

    app.post(&path)
        .token(bearer.clone())
        .json(json!({ "status": "maybe" }))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "maybe", "attendees": 1, "might_attendees": 1 }));

    app.get(&path)
        .token(bearer.clone())
        .await
        .assert_ok()
        .assert_json(json!({ "status": "maybe" }));

    app.post(&path)
        .token(bearer)
        .json(json!({ "status": "yes" }))
        .await
        .assert_unprocessable()
        .assert_json(json!({ "errors": { "status": ["The selected status is invalid."] } }));

    app.post(&path)
        .json(json!({ "status": "none" }))
        .await
        .assert_unauthorized();

    Ok(())
}

/// P8 repair: the PHP API listed the stored names as they were, an e-mail address included.
#[laravel::test]
async fn the_rsvp_names_never_carry_an_email_address(app: Application) -> laravel::Result<()> {
    let meetup = create!(Meetup::factory() { rsvp_enabled: true, attendees_public: true }).await?;
    let event = create!(MeetupEvent::factory() {
        meetup: &meetup,
        attendees: json!(["id_999|hal@example.com", "anon_x|Hal Finney"]),
    })
    .await?;
    let user = create!(User::factory() { name: "satoshi@example.com" }).await?;

    app.post(format!("/api/meetup-events/{}/rsvp", event.id))
        .token(token(&user).await?)
        .json(json!({ "status": "attending" }))
        .await
        .assert_ok()
        .assert_json(json!({ "attendee_names": ["Anonymous", "Hal Finney", "Anonymous"] }));

    Ok(())
}

#[laravel::test]
async fn rsvp_is_refused_when_the_meetup_switched_it_off(app: Application) -> laravel::Result<()> {
    let meetup = create!(Meetup::factory() { rsvp_enabled: false }).await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup }).await?;
    let user = User::factory().create().await?;

    app.post(format!("/api/meetup-events/{}/rsvp", event.id))
        .token(token(&user).await?)
        .json(json!({ "status": "attending" }))
        .await
        .assert_unprocessable()
        .assert_exact_json(json!({ "message": "Registration is disabled for this meetup." }));

    Ok(())
}

#[laravel::test]
async fn my_events_are_the_created_and_led_ones(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let led = led_by(&user).await?;
    let mine = create!(MeetupEvent::factory() { created_by: user.id, start: laravel::now().plus(1.day()) }).await?;
    let of_led = create!(MeetupEvent::factory() { meetup: &led, start: laravel::now().plus(2.days()) }).await?;
    let foreign = MeetupEvent::factory().create().await?;
    let bearer = token(&user).await?;

    let response = app.get("/api/my-meetup-events").token(bearer.clone()).await;
    response.assert_ok();
    let ids: Vec<_> = response.json()["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, [of_led.id, mine.id]);

    app.get(format!("/api/my-meetup-events/{}", mine.id))
        .token(bearer.clone())
        .await
        .assert_ok()
        .assert_json(json!({ "data": { "id": mine.id, "tags": [] } }));

    // Leading the meetup lets a user edit its events, but `mineShow` is the creator's alone.
    app.get(format!("/api/my-meetup-events/{}", of_led.id))
        .token(bearer.clone())
        .await
        .assert_forbidden();
    app.get(format!("/api/my-meetup-events/{}", foreign.id))
        .token(bearer)
        .await
        .assert_forbidden();
    app.get("/api/my-meetup-events").await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn an_event_change_is_delivered_to_approved_subscribers(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("203.0.113.10/*", 204);
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;
    let subscription = create!(WebhookSubscription::factory() {
        url: "https://203.0.113.10/hook",
        secret: laravel::crypt::encrypt_string("whsec_test")?,
        resources: laravel::db::Json(vec!["meetup-event".to_owned()]),
        approved_at: laravel::now(),
        active: true,
    })
    .await?;
    create!(WebhookSubscription::factory() {
        url: "https://203.0.113.11/hook",
        secret: laravel::crypt::encrypt_string("other")?,
        resources: laravel::db::Json(vec!["meetup".to_owned()]),
        active: true,
    })
    .await?;

    app.post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({ "meetup_id": meetup.id, "start": "2030-05-14 19:00" }))
        .await
        .assert_created();

    let deliveries = WebhookDelivery::query().get().await?;
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].subscription_id, subscription.id);
    assert!(deliveries[0].delivered_at.is_some());
    assert_eq!(deliveries[0].last_response_code, Some(204));

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let timestamp = request.header("x-portal-timestamp").unwrap_or_default();
        let mut mac = <hmac::Hmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(b"whsec_test").unwrap();
        hmac::Mac::update(&mut mac, format!("{timestamp}.").as_bytes());
        hmac::Mac::update(&mut mac, request.body());
        let expected = hex::encode(hmac::Mac::finalize(mac).into_bytes());

        request.url() == "https://203.0.113.10/hook"
            && request.has_header("x-portal-event", "meetup-event.created")
            && request.has_header("x-portal-delivery", &deliveries[0].id.to_string())
            && request.has_header("x-portal-signature", &expected)
            && request.data()["resource"] == "meetup-event"
    });

    Ok(())
}

#[laravel::test]
async fn a_private_webhook_target_is_never_contacted(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let queue = queue::fake();
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;
    let subscription = create!(WebhookSubscription::factory() {
        url: "https://127.0.0.1/hook",
        secret: laravel::crypt::encrypt_string("whsec_test")?,
        resources: laravel::db::Json(vec!["meetup-event".to_owned()]),
        approved_at: laravel::now(),
        active: true,
    })
    .await?;

    app.post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({ "meetup_id": meetup.id, "start": "2030-05-14 19:00" }))
        .await
        .assert_created();
    queue.assert_pushed_times::<app::changes::DeliverWebhook>(1);
    let delivery = WebhookDelivery::query().first().await?.unwrap();

    app.job(app::changes::DeliverWebhook {
        subscription_id: subscription.id,
        delivery_id: delivery.id,
    })
    .await
    .assert_failed();
    http.assert_sent_count(0);

    Ok(())
}

#[laravel::test]
async fn an_event_key_that_is_no_number_is_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    // The PHP app let Postgres reject the key with a 500 (P8 repair).
    app.patch("/api/meetup-events/abc")
        .token(token(&user).await?)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": "No query results for model [App\\Models\\MeetupEvent] abc" }));
    app.get("/api/meetup-events/abc/rsvp")
        .token(token(&user).await?)
        .await
        .assert_not_found();
    app.post("/api/meetup-events/abc/rsvp")
        .token(token(&user).await?)
        .json(json!({ "status": "attending" }))
        .await
        .assert_not_found();
    app.get("/api/my-meetup-events/abc")
        .token(token(&user).await?)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_recurrence_interval_is_at_most_365(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;
    let series = |interval: serde_json::Value| {
        json!({
            "meetup_id": meetup.id,
            "start": "2030-05-14 19:00",
            "recurrence_type": "weekly",
            "recurrence_interval": interval,
            "recurrence_end_date": "2030-06-04",
        })
    };

    // Past the integer column the PHP app failed with a 500, and two million weeks overflowed the
    // date span of the series here (P8 repair).
    for interval in [json!(3_000_000_000_i64), json!(2_000_000), json!(366)] {
        app.post("/api/meetup-events")
            .token(token(&leader).await?)
            .json(series(interval))
            .await
            .assert_unprocessable()
            .assert_invalid(&["recurrence_interval"]);
    }
    assert_eq!(MeetupEvent::query().count().await?, 0);

    app.post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(series(json!(365)))
        .await
        .assert_created();
    assert_eq!(MeetupEvent::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_date_from_2100_on_is_refused(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;
    let event = json!({ "meetup_id": meetup.id, "start": "2099-12-31 23:00" });

    // The clock ends near 9999-12-30T22:00Z (P8 repair).
    for (field, value) in [
        ("start", "9999-12-31 23:00"),
        ("end", "9999-12-31 23:30"),
        ("recurrence_end_date", "9999-12-31"),
    ] {
        let mut body = event.clone();
        body[field] = json!(value);
        app.post("/api/meetup-events")
            .token(token(&leader).await?)
            .json(body)
            .await
            .assert_unprocessable()
            .assert_invalid(&[field])
            .assert_invalid_messages(&[(field, "2100-01-01")]);
    }
    assert_eq!(MeetupEvent::query().count().await?, 0);

    // As in Laravel, a value that is no date fails `date` alone.
    let refused = app
        .post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({ "meetup_id": meetup.id, "start": "not a date" }))
        .await;
    refused.assert_unprocessable();
    assert_eq!(
        refused.json()["errors"]["start"],
        json!(["The start field must be a valid date."])
    );

    let created = app
        .post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(event)
        .await;
    created.assert_created();
    let id = created.json()["data"]["id"].as_i64().unwrap();
    app.patch(format!("/api/meetup-events/{id}"))
        .token(token(&leader).await?)
        .json(json!({ "start": "2100-01-01" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["start"]);

    Ok(())
}

#[laravel::test]
async fn a_recurrence_type_outside_the_enum_is_refused(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let meetup = led_by(&leader).await?;

    app.post("/api/meetup-events")
        .token(token(&leader).await?)
        .json(json!({
            "meetup_id": meetup.id,
            "start": "2030-05-14 19:00",
            "recurrence_type": "fortnightly",
            "recurrence_end_date": "2030-06-04",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["recurrence_type"]);
    assert_eq!(MeetupEvent::query().count().await?, 0);

    Ok(())
}
