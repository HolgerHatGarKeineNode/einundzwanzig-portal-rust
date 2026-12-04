use app::models::{City, Country, Media, Meetup, MeetupEvent, User};
use bech32::{Bech32, Hrp};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const MEMBER_HEX: &str = "3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d";

fn npub(hex_key: &str) -> String {
    bech32::encode::<Bech32>(Hrp::parse("npub").unwrap(), &hex::decode(hex_key).unwrap()).unwrap()
}

async fn franken() -> laravel::Result<Meetup> {
    let country = create!(Country::factory() { name: "Germany", code: "de" }).await?;
    let city = create!(City::factory() {
        country: &country,
        name: "Nürnberg",
        longitude: 11.0,
        latitude: 49.45,
    })
    .await?;

    create!(Meetup::factory() {
        city: &city,
        name: "Einundzwanzig Franken",
        slug: "einundzwanzig-franken",
        telegram_link: "https://t.me/franken",
        webpage: "https://franken.example",
        intro: "Stammtisch",
        github_data: serde_json::json!({ "top": "12", "left": 30.0, "state": ["BY"] }),
    })
    .await
}

#[laravel::test]
async fn the_map_lists_visible_meetups_in_the_php_shape(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("verein.einundzwanzig.space/*", 503);
    let meetup = franken().await?;
    create!(Meetup::factory() { visible_on_map: false }).await?;
    create!(MeetupEvent::factory() { meetup: &meetup, start: laravel::now().minus(1.day()) }).await?;
    let next = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: "2099-12-19T19:00:00Z".parse::<laravel::time::Timestamp>()?,
        attendees: serde_json::json!(["a", "b"]),
        might_attendees: serde_json::json!({ "x": "c" }),
        nostr_status: "Sent event abc123 to wss://relay.example",
    })
    .await?;
    create!(MeetupEvent::factory() { meetup: &meetup, start: "2100-01-01T00:00:00Z".parse::<laravel::time::Timestamp>()? })
        .await?;

    let origin = &laravel::config().app.url;

    let response = app.get("/api/meetups").await;
    response
        .assert_ok()
        .assert_header("cache-control", "no-cache, private")
        .assert_header_present("x-ratelimit-limit");

    assert_eq!(
        response.json(),
        json!([{
            "id": meetup.id,
            "has_room": false,
            "name": "Einundzwanzig Franken",
            "portalLink": format!("{origin}/de/meetup/einundzwanzig-franken"),
            "url": "https://t.me/franken",
            "top": "12",
            "left": 30,
            "country": "DE",
            "state": ["BY"],
            "city": "Nürnberg",
            "longitude": 11,
            "latitude": 49.45,
            "twitter_username": null,
            "website": "https://franken.example",
            "simplex": null,
            "signal": null,
            "nostr": null,
            "rsvp_enabled": true,
            "attendees_public": true,
            "next_event": {
                "id": next.id,
                "start": "2099-12-19T19:00:00.000000Z",
                "title": null,
                "portalLink": format!("{origin}/de/meetup/einundzwanzig-franken/event/{}", next.id),
                "location": null,
                "osm_name": null,
                "osm_type": null,
                "osm_id": null,
                "osm_address": null,
                "description": null,
                "link": null,
                "links": [],
                "attendees": 2,
                "might_attendees": 1,
                "nostr_attendees": 0,
                "nostr_might_attendees": 0,
                "nostr_note": "abc123",
            },
            "intro": null,
            "logo": null,
        }])
    );

    Ok(())
}

/// The PHP app's `MeetupApiTest` (issue #165): a client can only move off `link` once every
/// payload that carries it also carries `links`, and the nested `next_event` did not. `link` stays
/// beside it, read from the first entry.
#[laravel::test]
async fn the_next_event_carries_its_links_beside_the_old_link(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("verein.einundzwanzig.space/*", 503);
    let meetup = franken().await?;
    create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(7.days()),
        links: json!([{ "url": "https://first.example", "label": "Stream" }, { "url": "https://second.example" }]),
    })
    .await?;

    let body = app.get("/api/meetups").await.assert_ok().json();
    let next_event = &body[0]["next_event"];
    assert_eq!(next_event["link"], "https://first.example");
    assert_eq!(
        next_event["links"],
        json!([
            { "url": "https://first.example", "label": "Stream" },
            { "url": "https://second.example", "label": null },
        ])
    );

    Ok(())
}

#[laravel::test]
async fn presence_flags_add_the_intro_and_logo(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("verein.einundzwanzig.space/*", 503);
    let meetup = franken().await?;
    let logo = create!(Media::factory() { model: &meetup, file_name: "logo==.png" }).await?;
    another_meetup().await?;
    let origin = &laravel::config().app.url;

    let response = app.get("/api/meetups?withIntro=&withLogos=0").await;
    let body = response.assert_ok().json();

    assert_eq!(body[0]["intro"], "Stammtisch");
    assert_eq!(body[0]["logo"], format!("{origin}/storage/{}/logo%3D%3D.png", logo.id));
    assert_eq!(body[1]["logo"], format!("{origin}/img/domains/de-DE.jpg"));

    Ok(())
}

#[laravel::test]
async fn a_logo_url_stays_on_app_url_whatever_host_the_client_forwards(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("verein.einundzwanzig.space/*", 503);
    let meetup = franken().await?;
    let logo = create!(Media::factory() { model: &meetup, file_name: "logo.png" }).await?;
    let origin = &laravel::config().app.url;

    let response = app
        .get("/api/meetups?withLogos=0")
        .header("x-forwarded-host", "evil.example")
        .await;

    assert_eq!(
        response.assert_ok().json()[0]["logo"],
        format!("{origin}/storage/{}/logo.png", logo.id)
    );

    Ok(())
}

async fn another_meetup() -> laravel::Result<Meetup> {
    let city = City::query().first().await?.unwrap();

    create!(Meetup::factory() { city: &city }).await
}

#[laravel::test]
async fn a_meetup_with_an_association_member_has_a_room(app: Application) -> laravel::Result<()> {
    let year = laravel::now().format("%Y");
    let http = client::fake().with(
        &format!("verein.einundzwanzig.space/api/members/{year}"),
        json!([{ "npub": npub(MEMBER_HEX) }]),
    );
    let gated = franken().await?;
    let other = another_meetup().await?;
    let member = create!(User::factory() { nostr: npub(MEMBER_HEX) }).await?;
    gated.users().attach(&member).await?;

    let body = app.get("/api/meetups").await.assert_ok().json();

    assert_eq!(body[0]["id"], gated.id);
    assert_eq!(body[0]["has_room"], true);
    assert_eq!(body[1]["id"], other.id);
    assert_eq!(body[1]["has_room"], false);
    http.assert_sent_count(1);

    app.get("/api/meetups").await.assert_ok();
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test]
async fn an_unreachable_member_api_gates_no_meetup(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("verein.einundzwanzig.space/*", client::failed_connection());
    let meetup = franken().await?;
    let member = create!(User::factory() { nostr: npub(MEMBER_HEX) }).await?;
    meetup.users().attach(&member).await?;

    app.get("/api/meetups")
        .await
        .assert_ok()
        .assert_json(json!([{ "id": meetup.id, "has_room": false }]));

    Ok(())
}
