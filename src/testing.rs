use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    environment().refresh_database()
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
