//! Slugs stay byte for byte what the PHP app made of the same input (owner decision B1: "Die Slugs
//! bleiben, damit alle Links gültig bleiben"), whatever happens to the stored name.

use app::models::{City, PersonalAccessToken, User};
use laravel::model::create;
use laravel::testing::prelude::*;

/// `Str::slug($title, '-', 'de')` and `Str::slug($title)`, as the PHP app's voku/portable-ascii
/// made them.
const SLUGS: &[(&str, &str, &str)] = &[
    ("Einundzwanzig Köln", "einundzwanzig-koeln", "einundzwanzig-koln"),
    ("Straße", "strasse", "strasse"),
    ("GROẞE Runde", "grosse-runde", "grosse-runde"),
    ("Ärzte über Öl", "aerzte-ueber-oel", "arzte-uber-ol"),
    ("Café Crème", "cafe-creme", "cafe-creme"),
    ("東京", "", ""),
    (
        "Einundzwanzig 東京 Meetup",
        "einundzwanzig-meetup",
        "einundzwanzig-meetup",
    ),
    ("Bitcoin 🚀 Meetup", "bitcoin-meetup", "bitcoin-meetup"),
    ("🧡⚡", "", ""),
    ("Москва", "moskva", "moskva"),
    ("Ελλάδα", "ellada", "ellada"),
    ("한국", "", ""),
    ("Łódź", "lodz", "lodz"),
    ("İstanbul", "istanbul", "istanbul"),
    ("São Paulo", "sao-paulo", "sao-paulo"),
    ("Ñandú", "nandu", "nandu"),
    ("foo_bar@baz", "foo-bar-at-baz", "foo-bar-at-baz"),
    ("  --Hello--World--  ", "hello-world", "hello-world"),
    ("21 Bitcoin\u{200B}Meetup", "21-bitcoin-meetup", "21-bitcoin-meetup"),
    ("Zürich\r\nWinterthur", "zuerich-winterthur", "zurich-winterthur"),
];

#[test]
fn slugs_match_the_php_app() {
    for (title, german, english) in SLUGS {
        assert_eq!(app::php::slug::slug(title), *german, "{title:?}");
        assert_eq!(app::php::slug::english(title), *english, "{title:?}");
    }
}

async fn token(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

/// A new meetup's slug comes from its name as the PHP app normalised it, so a name whose stored
/// form changed still gets the slug it got before: a Hangul filler the slug drops, and a long name
/// whose line breaks moved the 250-byte cut.
#[laravel::test]
async fn a_new_meetup_gets_the_slug_the_php_rule_gives_its_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let city = City::factory().create().await?;
    let bearer = token(&user).await?;
    let long = format!("{} \n \n bcdefghijklmnop", "a".repeat(235));
    let cases = [
        ("Ein\u{3164}undzwanzig Hof", "einundzwanzig-hof"),
        (long.as_str(), &*format!("{}-bcdefghijk", "a".repeat(235))),
        ("Einundzwanzig\r\n\r\nKöln\u{2028}Süd", "einundzwanzig-koeln-sued"),
        ("Bitcoin 🚀 東京", "bitcoin"),
        ("東京", "-1"),
    ];

    for (name, slug) in cases {
        let created = app
            .post("/api/meetup")
            .token(&bearer)
            .json(json!({ "name": name, "city_id": city.id }))
            .await;
        created.assert_created();
        assert_eq!(created.json()["data"]["slug"], slug, "{name:?}");
    }

    Ok(())
}
