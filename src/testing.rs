use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

/// Every save of a user writes its blind indexes, so the test database needs a CipherSweet key.
/// `environment` keeps the one in the process environment, which the dump tests read.
pub fn configure() -> ApplicationBuilder {
    environment().refresh_database().with_env(
        "CIPHERSWEET_KEY",
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
    )
}

/// The test environment without a database refresh, for an application in another `APP_ENV`.
pub fn environment() -> ApplicationBuilder {
    crate::configure().for_testing(env!("CARGO_MANIFEST_DIR")).with_envs([
        ("APP_ENV", "testing"),
        ("APP_DEBUG", "true"),
        ("BCRYPT_ROUNDS", "4"),
        ("BROADCAST_CONNECTION", "discard"),
        ("CACHE_STORE", "memory"),
        ("FEATURE_STORE", "memory"),
        ("INERTIA_SSR", "false"),
        ("MAIL_MAILER", "log"),
        // No test reaches a real Nostr relay: "," is an empty list, while "" would mean the default.
        ("NOSTR_INDEXER_RELAYS", ","),
        ("NOSTR_NOTE_NSEC", ""),
        ("NOSTR_NOTE_RELAYS", ","),
        ("NOSTR_PROFILE_RELAYS", ","),
        ("NOSTR_PROFILE_SYNC_RELAYS", ","),
        ("NOSTR_PUBLISHER_NSEC", ""),
        ("NOSTR_RELAYS", ","),
        ("OTEL_SDK_DISABLED", "true"),
        ("QUEUE_CONNECTION", "sync"),
        ("SEARCH_ENGINE", "database"),
        ("SESSION_DRIVER", "memory"),
        ("SMS_SENDER", "log"),
        ("WORKFLOW_STORE", "memory"),
    ])
}

/// The PHP tests' `portalCountry()`: the country behind the `/de/...` segment page tests visit,
/// which answers 404 when no country carries it. An existing "de" is reused, so a test that builds
/// its own Germany still sees exactly one.
pub async fn portal_country() -> laravel::Result<crate::models::Country> {
    use crate::models::Country;

    match Country::query()
        .filter(crate::http::pages::country_is("de"))
        .first()
        .await?
    {
        Some(country) => Ok(country),
        None => laravel::model::create!(Country::factory() { code: "de" }).await,
    }
}
