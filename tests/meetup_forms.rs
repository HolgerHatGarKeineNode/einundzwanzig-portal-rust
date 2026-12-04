use app::models::{ApiChange, City, Country, Media, Meetup, User};
use bech32::{Bech32, Hrp};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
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

#[laravel::test]
async fn the_city_dialog_adds_a_city_and_picks_it(app: Application) -> laravel::Result<()> {
    let (country, creator, _) = german_meetup().await?;
    let city = |name: &str, latitude: &str| {
        json!({
            "newCityName": name,
            "newCityCountryId": country.id.to_string(),
            "newCityLatitude": latitude,
            "newCityLongitude": "10.57",
            "confirmDuplicateCity": false,
        })
    };

    inertia(app.post("/de/meetup-cities"), city("Ansbach", "49.3"))
        .acting_as(&creator)
        .await
        .assert_redirect()
        .assert_invalid(&["newCityName"]);
    inertia(app.post("/de/meetup-cities"), city("Feuchtwangen", "91"))
        .acting_as(&creator)
        .await
        .assert_redirect()
        .assert_invalid(&["newCityLatitude"]);

    let mut confirmed = city("Ansbach", "49.3");
    confirmed["confirmDuplicateCity"] = json!(true);
    inertia(app.post("/de/meetup-cities"), confirmed)
        .acting_as(&creator)
        .await
        .assert_redirect();
    let added = City::query()
        .filter(City::name.eq("Ansbach") & City::created_by.eq(creator.id))
        .first()
        .await?
        .unwrap();
    // `HasSlug` from "country_code region_code name"; this city has no region.
    assert_eq!(added.slug, "de-ansbach");
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("city"))
            .count()
            .await?,
        1
    );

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
