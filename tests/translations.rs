use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

mod page_shape;

/// The language picker's answer to a visitor who chose `lang_country`; its cookies carry the choice.
async fn choose(app: &Application, lang_country: &str) -> TestResponse {
    let chosen = app.get(format!("/change_lang_country/{lang_country}")).await;
    chosen.assert_redirect();
    chosen
}

/// The `translations` prop of the welcome page for a visitor who chose `lang_country`.
async fn translations(app: &Application, lang_country: &str) -> Map<String, Value> {
    let page = app
        .get("/welcome")
        .with_cookies_from(&choose(app, lang_country).await)
        .await
        .assert_inertia();
    let Some(Value::Object(translations)) = page.page().props.get("translations") else {
        panic!("no translations prop for {lang_country}");
    };
    translations.clone()
}

fn object<'a>(translations: &'a Map<String, Value>, key: &str) -> &'a Map<String, Value> {
    translations[key].as_object().expect(key)
}

#[laravel::test(app = page_shape::app)]
async fn each_portal_locale_gets_its_own_lines(app: Application) {
    for (lang_country, locale, login) in [
        ("cs-CZ", "cs", Some("Přihlásit se")),
        ("de-DE", "de", Some("Anmelden")),
        ("en-GB", "en", None),
        ("es-ES", "es", Some("Iniciar sesión")),
        ("hu-HU", "hu", Some("Bejelentkezés")),
        ("lv-LV", "lv", Some("Pieteikšanās")),
        ("nl-NL", "nl", Some("Inloggen")),
        ("pl-PL", "pl", Some("Logowanie")),
        ("pt-PT", "pt", Some("Iniciar Sessão")),
    ] {
        let translations = translations(&app, lang_country).await;
        let lines = object(&translations, "lines");

        assert_eq!(translations["locale"], locale);
        assert_eq!(translations["fallbackLocale"], "en");
        // A line equal to its key is left out: English `Login` is `Login`.
        assert_eq!(lines.get("Login").and_then(Value::as_str), login, "{locale}");
    }
}

#[laravel::test(app = page_shape::app)]
async fn an_empty_json_line_falls_back_to_the_key_and_groups_to_the_fallback_locale(app: Application) {
    let german = translations(&app, "de-DE").await;
    let lines = object(&german, "lines");

    // de.json has `"Kurse": ""`; Laravel shows the key.
    assert!(!lines.contains_key("Kurse"));
    assert_eq!(lines["pagination.next"], "Weiter &raquo;");

    // A locale of the allowed list without files of its own shows the keys and the fallback's groups.
    let french = translations(&app, "fr-FR").await;
    let lines = object(&french, "lines");
    assert_eq!(french["locale"], "fr");
    assert!(!lines.contains_key("Login"));
    assert_eq!(lines["pagination.next"], "Next &raquo;");
}

#[laravel::test(app = page_shape::app)]
async fn a_choice_key_the_locale_lacks_is_counted_in_the_fallback_locale(app: Application) {
    let spanish = translations(&app, "es-ES").await;
    let (lines, choices) = (object(&spanish, "lines"), object(&spanish, "choices"));

    assert_eq!(lines[":count Nutzer|:count Nutzer"], ":count usuario|:count usuarios");
    assert!(!choices.contains_key(":count Nutzer|:count Nutzer"));
    // es.json has no `city|cities`, so `trans_choice` takes the English line and English plural rule.
    assert_eq!(choices["city|cities"], "city|cities");

    let english = translations(&app, "en-GB").await;
    assert!(object(&english, "choices").is_empty());
}

#[laravel::test(app = page_shape::app)]
async fn the_client_keeps_the_lines_until_the_locale_or_the_lines_change(app: Application) {
    let page = app.get("/welcome").await.assert_inertia();
    let once = &page.page().metadata.once_props;
    let (key, state) = once
        .iter()
        .find(|(_, state)| state.prop == "translations")
        .expect("translations is a once prop");
    assert!(key.starts_with("translations.de."), "{key}");
    assert_eq!(state.prop, "translations");

    let english = app
        .get("/welcome")
        .with_cookies_from(&choose(&app, "en-GB").await)
        .await
        .assert_inertia();
    let english_key = english
        .page()
        .metadata
        .once_props
        .iter()
        .find(|(_, state)| state.prop == "translations")
        .expect("once prop")
        .0;
    assert!(english_key.starts_with("translations.en."), "{english_key}");

    let visit = |except: &str| {
        app.get("/welcome")
            .header("x-inertia", "true")
            .header("x-inertia-version", page.page().version.as_str())
            .header("x-inertia-except-once-props", except)
    };
    visit(key).await.assert_inertia().missing("translations");
    visit("translations.de.0000000000000000")
        .await
        .assert_inertia()
        .has("translations");
}

// laravel-rust reads app views from `resources/views` on disk in every mode, release included (`ViewFinder`).
#[laravel::test(app = page_shape::app)]
async fn the_document_language_follows_the_locale(app: Application) {
    let german = app.get("/welcome").await.assert_ok().text();
    assert!(german.contains(r#"<html lang="de">"#), "{german}");

    let spanish = app
        .get("/welcome")
        .with_cookies_from(&choose(&app, "es-ES").await)
        .await
        .assert_ok()
        .text();
    assert!(spanish.contains(r#"<html lang="es">"#), "{spanish}");
}
