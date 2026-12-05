use app::models::{ApiChange, City, Country, Media, Meetup, User};
use bech32::{Bech32, Hrp};
use laravel::http::client::{self, Attachment};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use laravel::{queue, storage};
use serde_json::Value;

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

/// The multipart fields Inertia's `objectToFormData` sends once the form carries a file.
fn multipart(body: &Value) -> Vec<(String, String)> {
    body.as_object()
        .unwrap()
        .iter()
        .map(|(key, value)| {
            let value = match value {
                Value::Bool(flag) => if *flag { "1" } else { "0" }.to_owned(),
                Value::Null => String::new(),
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            (key.clone(), value)
        })
        .collect()
}

/// A key for the encrypted columns of the account an unknown npub gets.
fn app_with_ciphersweet() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

fn npub(byte: char) -> String {
    let hex_key = byte.to_string().repeat(64);
    bech32::encode::<Bech32>(Hrp::parse("npub").unwrap(), &hex::decode(hex_key).unwrap()).unwrap()
}

/// Germany, a city in it, and a meetup there led by its creator.
async fn german_meetup() -> laravel::Result<(Country, User, Meetup)> {
    let country = create!(Country::factory() { code: "de", name: "Deutschland" }).await?;
    let city = create!(City::factory() { country: &country, name: "Ansbach" }).await?;
    let creator = User::factory().create().await?;
    let meetup = create!(Meetup::factory() { city: &city, created_by: creator.id }).await?;
    meetup.add_creator_as_leader().await?;
    Ok((country, creator, meetup))
}

fn fields(city_id: i64) -> Value {
    json!({
        "name": "Einundzwanzig Ansbach",
        "city_id": city_id.to_string(),
        "intro": "  Stammtisch  ",
        "telegram_link": null,
        "webpage": "https://ansbach.example",
        "twitter_username": null,
        "matrix_group": null,
        "nostr": null,
        "simplex": null,
        "signal": null,
        "community": "einundzwanzig",
        "github_data": null,
        "visible_on_map": true,
        "rsvp_enabled": true,
        "attendees_public": true,
        "nostr_publishing_enabled": false,
    })
}

#[laravel::test]
async fn the_create_form_is_for_signed_in_users_of_a_known_country(app: Application) -> laravel::Result<()> {
    let (_, creator, _) = german_meetup().await?;

    app.get("/de/meetup-create").await.assert_redirect_to(app_url("login"));
    app.get("/xx/meetup-create")
        .acting_as(&creator)
        .await
        .assert_not_found();
    app.get("/de/meetup-create")
        .acting_as(&creator)
        .await
        .assert_inertia()
        .component("Meetups/Form")
        .equals("meetup", Value::Null)
        .equals("leaders", Value::Null)
        .equals("form.visible_on_map", true)
        .equals("cities.0.label", "Ansbach (Deutschland)")
        .equals("urls.submit", app_url("de/meetups"))
        .equals("urls.cities", app_url("de/meetup-cities"));

    Ok(())
}

#[laravel::test]
async fn creating_leads_to_the_edit_form(app: Application) -> laravel::Result<()> {
    let (_, creator, existing) = german_meetup().await?;

    inertia(app.post("/de/meetups"), json!({ "name": "", "city_id": null }))
        .acting_as(&creator)
        .await
        .assert_redirect()
        .assert_invalid(&["name", "city_id"]);

    let response = inertia(app.post("/de/meetups"), fields(existing.city_id))
        .acting_as(&creator)
        .await;
    let meetup = Meetup::query()
        .filter(Meetup::name.eq("Einundzwanzig Ansbach"))
        .first()
        .await?
        .unwrap();
    response
        .assert_redirect_to(app_url(&format!("de/meetup-edit/{}", meetup.id)))
        .assert_session_has("status", "Meetup erfolgreich erstellt!");
    assert_eq!(meetup.intro.as_deref(), Some("Stammtisch"));
    assert_eq!(meetup.created_by, Some(creator.id));
    // The PHP create form has no publishing toggle, so a new meetup publishes by default.
    assert!(meetup.nostr_publishing_enabled);
    assert!(meetup.is_leader(&creator).await?);
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("meetup"))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn the_edit_form_is_for_who_may_update(app: Application) -> laravel::Result<()> {
    let (_, creator, meetup) = german_meetup().await?;
    let path = format!("/de/meetup-edit/{}", meetup.id);

    app.get(&path)
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();
    app.get(&path)
        .acting_as(&creator)
        .await
        .assert_inertia()
        .component("Meetups/Form")
        .equals("meetup.id", meetup.id)
        .equals("form.name", meetup.name.clone())
        .equals("form.city_id", meetup.city_id.to_string())
        .equals("leaders.0.id", creator.id)
        .equals("leaders.0.isCreator", true)
        .equals("urls.submit", app_url(&format!("de/meetups/{}", meetup.id)));

    Ok(())
}

/// P8 repair: the leaders and the creator are shown to every leader, so under their display names.
#[laravel::test]
async fn the_edit_form_never_shows_a_leaders_email_address(app: Application) -> laravel::Result<()> {
    let (_, mut creator, meetup) = german_meetup().await?;
    let leader = create!(User::factory() { name: "lea@example.com" }).await?;
    meetup.leaders().attach(&leader).await?;
    update!(creator {
        name: "ersteller@example.com"
    })
    .await?;

    app.get(format!("/de/meetup-edit/{}", meetup.id))
        .acting_as(&leader)
        .await
        .assert_inertia()
        .equals("meetup.creatorName", Value::Null)
        .equals("leaders.0.name", "Anonym")
        .equals("leaders.1.id", leader.id)
        .equals("leaders.1.name", "Anonym");

    Ok(())
}

#[laravel::test]
async fn saving_is_limited_to_ten_times_an_hour(app: Application) -> laravel::Result<()> {
    let (_, creator, meetup) = german_meetup().await?;
    let path = format!("/de/meetups/{}", meetup.id);

    for round in 0..10 {
        let mut body = fields(meetup.city_id);
        body["name"] = json!(format!("Runde {round}"));
        inertia(app.put(&path), body)
            .acting_as(&creator)
            .await
            .assert_redirect_to(app_url(&format!("de/meetup-edit/{}", meetup.id)))
            .assert_session_has("status", "Meetup erfolgreich aktualisiert!");
    }
    inertia(app.put(&path), fields(meetup.city_id))
        .acting_as(&creator)
        .await
        .assert_redirect()
        .assert_invalid_messages(&[(
            "rateLimit",
            "Zu viele Änderungen in kurzer Zeit. Bitte versuche es in einer Stunde erneut.",
        )]);
    assert_eq!(Meetup::find(meetup.id).await?.unwrap().name, "Runde 9");

    Ok(())
}

/// A Nominatim row of `AddCityFromMeetupFormTest`'s `meetupPlaceHit()`.
fn nominatim_hit(name: &str, category: &str, osm_id: i64) -> Value {
    json!({
        "osm_type": "relation",
        "osm_id": osm_id,
        "name": name,
        "display_name": format!("{name}, Kreis Soest, Nordrhein-Westfalen, Deutschland"),
        "lat": "51.6739",
        "lon": "8.3444",
        "category": category,
    })
}

fn sigulda() -> Value {
    json!({
        "osm_type": "relation",
        "osm_id": 1_792_254,
        "name": "Sigulda",
        "display_name": "Sigulda, Siguldas novads, Vidzeme, Lettland",
        "lat": "57.1539",
        "lon": "24.8544",
        "category": "boundary",
        "type": "administrative",
    })
}

/// `searchCity`: the dialog's search, as the browser sends it.
async fn search_city(app: &Application, user: &User, country: &Country, query: &str) -> TestResponse {
    app.get(format!(
        "/de/meetup-cities?newCityCountryId={}&newCityQuery={query}",
        country.id
    ))
    .header("accept", "application/json")
    .acting_as(user)
    .await
}

/// `chooseCity($index)`: the pick, as the dialog posts it.
async fn choose_city(
    app: &Application,
    user: &User,
    country: &Country,
    query: &str,
    index: i64,
    confirm: bool,
) -> TestResponse {
    let body = json!({
        "newCityCountryId": country.id.to_string(),
        "newCityQuery": query,
        "index": index,
        "confirmDuplicateCity": confirm,
    });
    inertia(app.post("/de/meetup-cities"), body).acting_as(user).await
}

fn decimal(value: Option<laravel::numeric::Decimal>) -> Option<f64> {
    value.map(|value| value.to_string().parse().unwrap())
}

/// `AddCityFromMeetupFormTest`: a town is searched as a settlement in the chosen country, and its
/// hit becomes the city with the hit's coordinates and OSM reference.
#[laravel::test]
async fn the_city_dialog_creates_the_city_from_a_settlement_hit(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        json!([nominatim_hit("Lippstadt", "place", 123_456)]),
    );
    let (country, creator, meetup) = german_meetup().await?;

    search_city(&app, &creator, &country, "Lippstadt")
        .await
        .assert_ok()
        .assert_json(json!({
            "results": [{
                "osm_type": "relation",
                "osm_id": 123_456,
                "osm_name": "Lippstadt",
                "osm_address": "Lippstadt, Kreis Soest, Nordrhein-Westfalen, Deutschland",
            }],
            "failed": false,
        }));
    http.assert_sent(|request| {
        let url = request.url();
        url.contains("q=Lippstadt&") && url.contains("countrycodes=de") && url.contains("featureType=settlement")
    });

    let response = choose_city(&app, &creator, &country, "Lippstadt", 0, false).await;
    let city = City::query()
        .filter(City::name.eq("Lippstadt"))
        .first()
        .await?
        .expect("created");
    response
        .assert_redirect()
        .assert_session_has("created_city_id", city.id);
    assert_eq!(city.country_id, country.id);
    assert_eq!((city.latitude, city.longitude), (51.6739, 8.3444));
    assert_eq!(
        (city.osm_type.as_deref(), city.osm_id),
        (Some("relation"), Some(123_456))
    );
    assert_eq!(
        (decimal(city.osm_lat), decimal(city.osm_lon)),
        (Some(51.6739), Some(8.3444))
    );
    assert_eq!(city.created_by, Some(creator.id));
    // `HasSlug` from "country_code region_code name"; this city has no region.
    assert_eq!(city.slug, "de-lippstadt");
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("city"))
            .count()
            .await?,
        1
    );
    // The pick searched again and found the answer in the cache.
    http.assert_sent_count(1);

    // Both forms' dialogs post to the same place.
    app.get(format!("/de/meetup-edit/{}", meetup.id))
        .acting_as(&creator)
        .await
        .assert_inertia()
        .equals("urls.cities", app_url("de/meetup-cities"));

    Ok(())
}

#[laravel::test]
async fn the_city_dialog_picks_the_city_with_the_hits_osm_reference(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        json!([nominatim_hit("Lippstadt", "place", 123_456)]),
    );
    let (country, creator, _) = german_meetup().await?;
    let existing = create!(City::factory() {
        country: &country,
        name: "Alt-Lippstadt",
        osm_type: "relation",
        osm_id: 123_456,
    })
    .await?;

    choose_city(&app, &creator, &country, "Lippstadt", 0, false)
        .await
        .assert_redirect()
        .assert_session_has("created_city_id", existing.id);
    assert_eq!(City::query().filter(City::osm_id.eq(123_456)).count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_same_named_city_waits_for_the_confirmation(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        json!([nominatim_hit("Lippstadt", "place", 123_456)]),
    );
    let (country, creator, _) = german_meetup().await?;
    let namesake = create!(City::factory() { country: &country, name: "Lippstadt" }).await?;
    let lippstadts = || City::query().filter(City::name.eq("Lippstadt")).count();

    choose_city(&app, &creator, &country, "Lippstadt", 0, false)
        .await
        .assert_redirect()
        .assert_session_missing("created_city_id")
        .assert_session_where("city_duplicates", |duplicates: Vec<Value>| {
            duplicates.len() == 1 && duplicates[0]["id"] == namesake.id
        });
    assert_eq!(lippstadts().await?, 1);

    let response = choose_city(&app, &creator, &country, "Lippstadt", 0, true).await;
    let created = City::query()
        .filter(City::name.eq("Lippstadt"))
        .order_by(City::id.desc())
        .first()
        .await?
        .unwrap();
    response
        .assert_redirect()
        .assert_session_has("created_city_id", created.id);
    assert_eq!(lippstadts().await?, 2);

    Ok(())
}

/// Issue #148: Sigulda, like most EU towns, is an administrative boundary, not a place; a street
/// of the town's name is neither and never becomes a city.
#[laravel::test]
async fn a_boundary_hit_is_a_town_and_a_highway_hit_is_not(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        json!([sigulda(), nominatim_hit("Siguldas iela", "highway", 77)]),
    );
    let (country, creator, _) = german_meetup().await?;

    let found = search_city(&app, &creator, &country, "Sigulda").await;
    found.assert_ok().assert_json_count_at("results", 1);
    assert_eq!(found.json()["results"][0]["osm_name"], "Sigulda");
    assert_eq!(found.json()["results"][0]["osm_id"], 1_792_254);

    choose_city(&app, &creator, &country, "Sigulda", 0, false)
        .await
        .assert_redirect();
    let city = City::query()
        .filter(City::name.eq("Sigulda"))
        .first()
        .await?
        .expect("created");
    assert_eq!((city.latitude, city.longitude), (57.1539, 24.8544));
    assert_eq!(city.osm_id, Some(1_792_254));
    assert_eq!(City::query().filter(City::osm_id.eq(77)).count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn no_town_found_is_not_an_outage(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        client::sequence()
            .push(json!([nominatim_hit("Lippe", "highway", 78)]))
            .push(json!([])),
    );
    let (country, creator, _) = german_meetup().await?;

    for query in ["Lippe", "Nirgendwo"] {
        search_city(&app, &creator, &country, query)
            .await
            .assert_ok()
            .assert_json(json!({ "results": [], "failed": false }));
    }

    Ok(())
}

#[laravel::test]
async fn the_search_needs_a_country_and_three_characters_before_it_asks(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        json!([nominatim_hit("Lin", "place", 79)]),
    );
    let (country, creator, _) = german_meetup().await?;

    app.get("/de/meetup-cities?newCityQuery=Lippstadt")
        .header("accept", "application/json")
        .acting_as(&creator)
        .await
        .assert_status(422)
        .assert_invalid(&["newCityCountryId"]);
    for query in ["L", "Li"] {
        search_city(&app, &creator, &country, query)
            .await
            .assert_status(422)
            .assert_invalid(&["newCityQuery"]);
    }
    http.assert_nothing_sent();

    search_city(&app, &creator, &country, "Lin")
        .await
        .assert_ok()
        .assert_json_count_at("results", 1);
    http.assert_sent(|request| request.url().contains("q=Lin&") && request.url().contains("featureType=settlement"));

    Ok(())
}

/// `trySearch()`: a failed search says so, and is asked again next time.
#[laravel::test]
async fn an_outage_is_not_an_empty_result_and_is_not_cached(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        client::sequence()
            .push(500)
            .push(json!([nominatim_hit("Lippstadt", "place", 123_456)])),
    );
    let (country, creator, _) = german_meetup().await?;

    search_city(&app, &creator, &country, "Lippstadt")
        .await
        .assert_ok()
        .assert_json(json!({ "results": [], "failed": true }));
    search_city(&app, &creator, &country, "Lippstadt")
        .await
        .assert_ok()
        .assert_json_path("failed", false)
        .assert_json_count_at("results", 1);
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test]
async fn a_dead_connection_is_an_outage(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("nominatim.openstreetmap.org/search*", client::failed_connection());
    let (country, creator, _) = german_meetup().await?;

    search_city(&app, &creator, &country, "Lippstadt")
        .await
        .assert_ok()
        .assert_json(json!({ "results": [], "failed": true }));

    Ok(())
}

/// The results are the server's own search, as `#[Locked]` kept them: an index it did not return
/// and a hit the browser makes up create nothing.
#[laravel::test]
async fn only_a_hit_the_search_returned_becomes_a_city(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        client::sequence()
            .push(json!([nominatim_hit("Lippstadt", "place", 123_456)]))
            .push(json!([])),
    );
    let (country, creator, _) = german_meetup().await?;
    let before = City::query().count().await?;

    choose_city(&app, &creator, &country, "Lippstadt", 99, false)
        .await
        .assert_redirect()
        .assert_session_missing("created_city_id");
    let forged = json!({
        "newCityCountryId": country.id.to_string(),
        "newCityQuery": "Forgedstadt",
        "index": 0,
        "newCityResults": [{
            "osm_type": "relation",
            "osm_id": 62_422,
            "osm_name": "Forgedstadt",
            "osm_lat": 1,
            "osm_lon": 2,
            "category": "place",
        }],
    });
    inertia(app.post("/de/meetup-cities"), forged)
        .acting_as(&creator)
        .await
        .assert_redirect()
        .assert_session_missing("created_city_id");
    assert_eq!(City::query().count().await?, before);

    Ok(())
}

#[laravel::test(app = app_with_ciphersweet)]
async fn leaders_are_managed_on_the_edit_form(app: Application) -> laravel::Result<()> {
    let (_, creator, meetup) = german_meetup().await?;
    let path = format!("/de/meetups/{}/leaders", meetup.id);
    let edit = app_url(&format!("de/meetup-edit/{}", meetup.id));

    inertia(app.post(&path), json!({ "leaderNpub": npub('d') }))
        .acting_as(&creator)
        .await
        .assert_redirect_to(&edit)
        .assert_session_has("leader_status", "Leader eingesetzt.");
    let delegate = User::query().filter(User::nostr.eq(npub('d'))).first().await?.unwrap();
    assert!(meetup.is_leader(&delegate).await?);

    app.delete(format!("{path}/{}", creator.id))
        .acting_as(&delegate)
        .await
        .assert_forbidden();
    app.delete(format!("{path}/{}", delegate.id))
        .acting_as(&creator)
        .await
        .assert_redirect_to(&edit)
        .assert_session_has("leader_status", "Leader entzogen.");
    assert!(!meetup.is_leader(&delegate).await?);

    Ok(())
}

#[laravel::test]
async fn the_dashboard_adds_and_removes_my_meetups(app: Application) -> laravel::Result<()> {
    let (_, _, meetup) = german_meetup().await?;
    let user = User::factory().create().await?;

    inertia(
        app.post("/de/dashboard/meetups"),
        json!({ "selectedMeetupId": meetup.id }),
    )
    .acting_as(&user)
    .await
    .assert_redirect_to(app_url("de/dashboard"));
    assert!(meetup.has_member(&user).await?);

    app.get("/de/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("availableMeetups", json!([]));

    app.delete(format!("/de/dashboard/meetups/{}", meetup.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(app_url("de/dashboard"));
    assert!(!meetup.has_member(&user).await?);

    Ok(())
}

#[laravel::test(app = app_with_ciphersweet)]
async fn a_stranger_neither_saves_the_meetup_nor_manages_its_leaders(app: Application) -> laravel::Result<()> {
    let (_, creator, meetup) = german_meetup().await?;
    let stranger = User::factory().create().await?;
    let mut body = fields(meetup.city_id);
    body["name"] = json!("Gekapert");

    inertia(app.put(format!("/de/meetups/{}", meetup.id)), body)
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    inertia(
        app.post(format!("/de/meetups/{}/leaders", meetup.id)),
        json!({ "leaderNpub": npub('e') }),
    )
    .acting_as(&stranger)
    .await
    .assert_forbidden();
    app.delete(format!("/de/meetups/{}/leaders/{}", meetup.id, creator.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    let kept = Meetup::find(meetup.id).await?.unwrap();
    assert_eq!(kept.name, meetup.name);
    assert!(kept.is_leader(&creator).await?);
    assert!(User::query().filter(User::nostr.eq(npub('e'))).first().await?.is_none());

    Ok(())
}

/// An edit with a new logo is a multipart `PUT`, as Inertia sends it; without a file it is JSON.
#[laravel::test]
async fn an_edit_saves_with_and_without_a_new_logo(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let _queue = queue::fake();
    let (_, creator, meetup) = german_meetup().await?;
    let edit = app_url(&format!("de/meetup-edit/{}", meetup.id));
    let path = format!("/de/meetups/{}", meetup.id);

    inertia(app.put(&path), fields(meetup.city_id))
        .acting_as(&creator)
        .await
        .assert_redirect_to(&edit)
        .assert_valid(&[]);
    let mut body = fields(meetup.city_id);
    body["intro"] = json!("Mit Logo");
    app.put(&path)
        .acting_as(&creator)
        .header("x-inertia", "true")
        .form(multipart(&body))
        .attach("logo", Attachment::fake_image("logo.png", 64, 64))
        .await
        .assert_redirect_to(&edit)
        .assert_valid(&[]);

    assert_eq!(
        Meetup::find(meetup.id).await?.unwrap().intro.as_deref(),
        Some("Mit Logo")
    );
    let logos = Media::query()
        .filter(Media::model_id.eq(meetup.id) & Media::collection_name.eq("logo"))
        .count()
        .await?;
    assert_eq!(logos, 1);

    Ok(())
}

/// A URL of exactly `length` characters.
fn url_of_length(length: usize) -> String {
    let prefix = "https://example.com/";
    format!("{prefix}{}", "a".repeat(length - prefix.len()))
}

/// The PHP app's create and edit forms (fd926e8): the URLs take the 2048 of their widened
/// columns, the signal link its 510, and the SimpleX link any length.
#[laravel::test]
async fn both_forms_take_the_limits_of_the_widened_columns(app: Application) -> laravel::Result<()> {
    let (_, creator, meetup) = german_meetup().await?;
    let edit = format!("/de/meetups/{}", meetup.id);
    let mut too_long = fields(meetup.city_id);
    too_long["telegram_link"] = json!(url_of_length(2049));
    too_long["webpage"] = json!(url_of_length(2049));
    too_long["signal"] = json!("s".repeat(511));
    too_long["simplex"] = json!("x".repeat(5000));
    let mut longest = fields(meetup.city_id);
    longest["telegram_link"] = json!(url_of_length(2048));
    longest["webpage"] = json!(url_of_length(2048));
    longest["signal"] = json!("s".repeat(510));
    longest["simplex"] = json!("x".repeat(5000));

    for request in [app.post("/de/meetups"), app.put(&edit)] {
        inertia(request, too_long.clone())
            .acting_as(&creator)
            .await
            .assert_invalid(&["telegram_link", "webpage", "signal"])
            .assert_valid(&["simplex"]);
    }

    inertia(app.post("/de/meetups"), longest.clone())
        .acting_as(&creator)
        .await
        .assert_session_has("status", "Meetup erfolgreich erstellt!");
    longest["name"] = json!("Einundzwanzig Ansbach-Land");
    inertia(app.put(&edit), longest)
        .acting_as(&creator)
        .await
        .assert_session_has("status", "Meetup erfolgreich aktualisiert!");
    let saved = Meetup::query().get().await?;
    assert_eq!(saved.len(), 2);
    for meetup in saved {
        assert_eq!(meetup.telegram_link.as_deref().map(str::len), Some(2048));
        assert_eq!(meetup.webpage.as_deref().map(str::len), Some(2048));
        assert_eq!(meetup.signal.as_deref().map(str::len), Some(510));
        assert_eq!(meetup.simplex.as_deref().map(str::len), Some(5000));
    }

    Ok(())
}
