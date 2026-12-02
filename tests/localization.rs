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

#[laravel::test(app = app_with_a_locale_probe)]
async fn a_first_visit_prefers_the_browser_language(app: Application) -> laravel::Result<()> {
    app.get("http://portal.einundzwanzig.space/locale-probe")
        .header("accept-language", "nl-BE,nl;q=0.9")
        .await
        .assert_session_has("lang_country", "nl-BE")
        .assert_session_has("locale", "nl")
        .assert_json(json!({ "locale": "nl" }));

    Ok(())
}

#[laravel::test(app = app_with_a_locale_probe)]
async fn a_stored_choice_is_kept(app: Application) -> laravel::Result<()> {
    app.get("http://portal.einundzwanzig.space/locale-probe")
        .with_session(json!({ "lang_country": "pl-PL", "locale": "pl" }))
        .header("accept-language", "nl")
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
