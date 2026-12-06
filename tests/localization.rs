use app::localization::{self, Domain, preferred_lang_country};
use app::models::User;
use laravel::model::create;
use laravel::prelude::*;
use laravel::testing::prelude::*;

/// What the locale middleware decided for the request.
async fn locale_probe() -> Json<serde_json::Value> {
    Json(json!({
        "locale": localization::locale(),
        "translator_locale": localization::translator_locale(),
        "timezone": localization::timezone(),
        "app_name": Domain::current().app_name,
    }))
}

/// The app's own routes plus the probe on a web and an API route.
fn app_with_a_locale_probe() -> Application {
    app::testing::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/locale-probe", locale_probe);
            });
            routing.api(|route| {
                route.get("/locale-probe", locale_probe);
            });
        })
        .create()
}

#[test]
fn an_exact_language_and_country_beats_a_bare_language() {
    assert_eq!(preferred_lang_country(Some("fr, nl-BE;q=0.1")), Some("nl-BE"));
}

#[test]
fn a_bare_language_takes_the_first_allowed_country_of_that_language() {
    assert_eq!(preferred_lang_country(Some("pt")), Some("pt-PT"));
    assert_eq!(preferred_lang_country(Some("en")), Some("en-AU"));
}

#[test]
fn the_country_is_uppercased_and_quality_orders_the_tags() {
    assert_eq!(preferred_lang_country(Some("en-us")), Some("en-US"));
    assert_eq!(preferred_lang_country(Some("hu-HU;q=0.5, pl-PL;q=0.8")), Some("pl-PL"));
}

#[test]
fn a_quality_of_zero_counts_as_one_like_the_php_package() {
    assert_eq!(preferred_lang_country(Some("hu;q=0, pl;q=0.9")), Some("hu-HU"));
}

#[test]
fn nothing_supported_means_no_browser_choice() {
    assert_eq!(preferred_lang_country(None), None);
    assert_eq!(preferred_lang_country(Some("xx-YY, zz")), None);
}

#[test]
fn each_portal_host_has_its_language_and_unknown_hosts_get_the_german_portal() {
    let indiana = Domain::for_host("portal.bitcoindiana.org");
    assert_eq!((indiana.locale.as_str(), indiana.country.as_str()), ("en", "us"));
    assert_eq!(indiana.region.as_deref(), Some("in"));
    assert_eq!(Domain::for_host("portal.eenentwintig.net").country, "nl");
    assert_eq!(
        Domain::for_host("partner.example.org"),
        Domain::for_host("portal.einundzwanzig.space")
    );
}

#[laravel::test(app = app_with_a_locale_probe)]
async fn a_first_visit_takes_the_portal_language_without_a_browser_preference(app: Application) -> laravel::Result<()> {
    app.get("http://portal.huszonegy.world/locale-probe")
        .await
        .assert_ok()
        .assert_session_has("lang_country", "hu-HU")
        .assert_session_has("locale", "hu")
        .assert_json(json!({
            "locale": "hu",
            "translator_locale": "hu",
            "timezone": "Europe/Berlin",
            "app_name": "HUSZONEGY Portál",
        }));

    Ok(())
}

// Owner decision 2026-12-05: the portal's language beats the browser's, unlike the PHP app.
#[laravel::test(app = app_with_a_locale_probe)]
async fn a_first_visit_takes_the_portal_language_over_the_browser_language(app: Application) -> laravel::Result<()> {
    for (host, browser, lang_country, locale) in [
        ("portal.huszonegy.world", "en-US", "hu-HU", "hu"),
        ("portal.einundzwanzig.space", "en-US", "de-DE", "de"),
        ("portal.bitcoindiana.org", "de-DE,de;q=0.9", "en-US", "en"),
    ] {
        app.get(format!("http://{host}/locale-probe"))
            .header("accept-language", browser)
            .await
            .assert_ok()
            .assert_session_has("lang_country", lang_country)
            .assert_session_has("locale", locale)
            .assert_json(json!({ "locale": locale, "translator_locale": locale }));
    }

    Ok(())
}

#[laravel::test(app = app_with_a_locale_probe)]
async fn a_language_chosen_after_the_first_visit_sticks(app: Application) -> laravel::Result<()> {
    let first = app
        .get("http://portal.huszonegy.world/locale-probe")
        .header("accept-language", "en-US")
        .await;
    first.assert_json(json!({ "locale": "hu" }));
    let switched = app
        .get("http://portal.huszonegy.world/change_lang_country/en-GB")
        .with_cookies_from(&first)
        .await;
    switched.assert_redirect();

    app.get("http://portal.huszonegy.world/locale-probe")
        .with_cookies_from(&switched)
        .header("accept-language", "hu-HU")
        .await
        .assert_session_has("lang_country", "en-GB")
        .assert_json(json!({ "locale": "en", "app_name": "HUSZONEGY Portál" }));

    Ok(())
}

#[laravel::test(app = app_with_a_locale_probe)]
async fn a_stored_choice_is_kept(app: Application) -> laravel::Result<()> {
    app.get("http://portal.huszonegy.world/locale-probe")
        .with_session(json!({ "lang_country": "pl-PL", "locale": "pl" }))
        .await
        .assert_session_has("lang_country", "pl-PL")
        .assert_json(json!({ "locale": "pl" }));

    Ok(())
}

#[laravel::test(app = app_with_a_locale_probe)]
async fn a_signed_in_user_sees_their_timezone(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { timezone: "America/New_York" }).await?;

    app.get("/locale-probe")
        .acting_as(&user)
        .await
        .assert_json(json!({ "timezone": "America/New_York" }));

    Ok(())
}

#[laravel::test(app = app_with_a_locale_probe)]
async fn an_empty_user_timezone_counts_as_unset(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { timezone: "" }).await?;

    app.get("/locale-probe")
        .acting_as(&user)
        .await
        .assert_json(json!({ "timezone": "Europe/Berlin" }));

    Ok(())
}

#[laravel::test(app = app_with_a_locale_probe)]
async fn the_host_is_matched_in_lowercase(app: Application) -> laravel::Result<()> {
    app.get("http://PORTAL.Huszonegy.World/locale-probe")
        .await
        .assert_json(json!({ "app_name": "HUSZONEGY Portál" }));

    Ok(())
}

#[laravel::test(app = app_with_a_locale_probe)]
async fn the_api_translates_into_english_and_keeps_the_app_locale(app: Application) -> laravel::Result<()> {
    app.get("/api/locale-probe").await.assert_ok().assert_json(json!({
        "locale": "de",
        "translator_locale": "en",
        "timezone": "UTC",
    }));

    Ok(())
}

#[laravel::test]
async fn sentences_fall_back_to_the_key_and_groups_to_english(_app: Application) -> laravel::Result<()> {
    localization::set_locale("de");
    assert_eq!(localization::trans("Back").await?, "Zurück");
    // An empty translation counts as missing, as PHP's `$line ?: $key` treats it.
    assert_eq!(localization::trans("Meetups").await?, "Meetups");
    assert_eq!(
        localization::trans("Not a translated sentence.").await?,
        "Not a translated sentence."
    );
    assert_eq!(
        localization::trans("auth.failed").await?,
        "Diese Kombination aus Zugangsdaten wurde nicht in unserer Datenbank gefunden."
    );
    assert_eq!(localization::trans("countries.DE").await?, "Deutschland");

    localization::set_locale("hu");
    assert_eq!(localization::trans("countries.DE").await?, "countries.DE");

    Ok(())
}

#[laravel::test]
async fn placeholders_take_the_plain_capitalized_and_uppercase_forms(_app: Application) -> laravel::Result<()> {
    localization::set_locale("en");

    assert_eq!(
        localization::trans_with("validation.required", &[("attribute", "name")]).await?,
        "The name field is required."
    );
    assert_eq!(
        localization::trans_with(":Name and :NAME and :name", &[("name", "ada")]).await?,
        "Ada and ADA and ada"
    );

    Ok(())
}

#[laravel::test]
async fn choices_follow_the_plural_rule_of_each_locale(_app: Application) -> laravel::Result<()> {
    const CREATED: &str = ":count Event erfolgreich erstellt!|:count Events erfolgreich erstellt!";
    let choose = |count| localization::trans_choice(CREATED, count);

    localization::set_locale("de");
    assert_eq!(choose(1).await?, "1 Event erfolgreich erstellt!");
    assert_eq!(choose(0).await?, "0 Events erfolgreich erstellt!");
    assert_eq!(choose(4).await?, "4 Events erfolgreich erstellt!");

    localization::set_locale("cs");
    assert_eq!(choose(1).await?, "1 událost byla úspěšně vytvořena!");
    assert_eq!(choose(3).await?, "3 události byly úspěšně vytvořeny!");
    assert_eq!(choose(5).await?, "5 událostí bylo úspěšně vytvořeno!");

    localization::set_locale("pl");
    assert_eq!(choose(1).await?, "1 wydarzenie zostało pomyślnie utworzone!");
    assert_eq!(choose(22).await?, "22 wydarzenia zostały pomyślnie utworzone!");
    assert_eq!(choose(12).await?, "12 wydarzeń zostało pomyślnie utworzonych!");

    localization::set_locale("lv");
    assert_eq!(choose(0).await?, "0 pasākumu veiksmīgi izveidots!");
    assert_eq!(choose(21).await?, "21 pasākums veiksmīgi izveidots!");
    assert_eq!(choose(11).await?, "11 pasākumi veiksmīgi izveidoti!");

    // A locale without the line counts it in the fallback locale, English.
    localization::set_locale("fr");
    assert_eq!(choose(1).await?, "1 event successfully created!");

    localization::set_locale("de");
    let explicit = "{0} Keine Events|[1,4] Wenige: :count|[5,*] Viele: :count";
    assert_eq!(localization::trans_choice(explicit, 0).await?, "Keine Events");
    assert_eq!(localization::trans_choice(explicit, 3).await?, "Wenige: 3");
    assert_eq!(localization::trans_choice(explicit, 9).await?, "Viele: 9");

    Ok(())
}

#[laravel::test]
async fn the_language_switch_stores_the_choice_and_goes_back(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { lang_country: "en-US" }).await?;
    let back = format!("{}/de/meetups", laravel::config().app.url.trim_end_matches('/'));

    app.get("/change_lang_country/de-DE")
        .acting_as(&user)
        .from(&back)
        .await
        .assert_redirect_to(&back)
        .assert_session_has("lang_country", "de-DE")
        .assert_session_has("locale", "de")
        .assert_session_has("lang_country_chosen", "de-DE");
    assert_eq!(
        User::find(user.id).await?.unwrap().lang_country.as_deref(),
        Some("de-DE")
    );

    Ok(())
}

#[laravel::test]
async fn the_language_switch_ignores_a_language_outside_the_list(app: Application) -> laravel::Result<()> {
    let back = format!("{}/de/meetups", laravel::config().app.url.trim_end_matches('/'));

    app.get("/change_lang_country/xx-XX")
        .with_session(json!({ "lang_country": "pl-PL", "locale": "pl" }))
        .from(&back)
        .await
        .assert_redirect_to(&back)
        .assert_session_has("lang_country", "pl-PL")
        .assert_session_missing("lang_country_chosen");

    Ok(())
}

fn app_with_ciphersweet() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

/// The switch's `$user->save()` runs CipherSweet's `saving` observer, which encrypts the row afresh.
#[laravel::test(app = app_with_ciphersweet)]
async fn the_language_switch_stores_fresh_ciphertexts_even_for_the_same_language(
    app: Application,
) -> laravel::Result<()> {
    let user = User::create_for_login("satoshi@example.org", Some("02abcdef"), None).await?;
    User::find_or_fail(user.id).await?.save_lang_country("de-DE").await?;
    let before = User::find_or_fail(user.id).await?;

    app.get("/change_lang_country/de-DE")
        .acting_as(&before)
        .await
        .assert_redirect();

    let after = User::find_or_fail(user.id).await?;
    assert_eq!(after.lang_country.as_deref(), Some("de-DE"));
    assert_ne!(after.email, before.email);
    assert_ne!(after.public_key, before.public_key);
    assert_eq!(after.email_address().await?.as_deref(), Some("satoshi@example.org"));
    assert_eq!(after.public_key_plaintext().await?.as_deref(), Some("02abcdef"));

    Ok(())
}
