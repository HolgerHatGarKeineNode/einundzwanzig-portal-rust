use laravel::config::Section;
use laravel::time::ExactDuration;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Clone, Section)]
pub struct CipherSweetConfig {
    /// The root key the PHP app reads from the same variable.
    #[env("CIPHERSWEET_KEY")]
    pub key: Option<String>,
}

#[derive(Clone, Section)]
pub struct PassportConfig {
    /// The PEM public key, as Passport reads it from the same variable; when empty, the guard reads
    /// `storage/oauth-public.key` like Passport does.
    #[env("PASSPORT_PUBLIC_KEY")]
    pub public_key: Option<String>,
}

#[derive(Clone, Section)]
pub struct SanctumConfig {
    /// Sanctum's `expiration`: how long after `created_at` a token stops working. The PHP app keeps
    /// the package default, `null`, so tokens expire only through `expires_at`.
    #[env("SANCTUM_EXPIRATION", minutes)]
    pub expiration: Option<ExactDuration>,
}

#[derive(Clone, Section)]
pub struct VereinGateConfig {
    /// The Bearer token the association's site sends to `/api/verein/gated-meetups`. Without one,
    /// every request is refused.
    #[env("VEREIN_GATE_TOKEN")]
    pub token: Option<String>,
}

#[derive(Clone, Section)]
pub struct ImageConfig {
    /// The directory `/img` reads its sources from; `storage/app`, as in the PHP app, when unset.
    #[env("IMAGE_SOURCE_ROOT")]
    pub source_root: Option<String>,
}

#[derive(Clone, Section)]
pub struct NostrConfig {
    /// The relays the calendar is published to and that an address names as hints.
    #[env("NOSTR_RELAYS", separator = ",")]
    pub relays: Option<Vec<String>>,
}

impl NostrConfig {
    /// The PHP config's `array_filter(array_map('trim', explode(',', ..)))` over its default.
    pub fn relays(&self) -> Vec<String> {
        const DEFAULT: [&str; 2] = ["wss://nos.lol", "wss://relay.damus.io"];

        self.relays
            .clone()
            .unwrap_or_else(|| DEFAULT.map(str::to_owned).to_vec())
            .iter()
            .map(|relay| crate::php::trim(relay).to_owned())
            .filter(|relay| !relay.is_empty())
            .collect()
    }
}

#[derive(Clone, Section)]
pub struct RealtimeConfig {
    /// `einundzwanzig.realtime.public_host`: the WebSocket host as browsers reach it, `host[:port]`.
    #[env("REVERB_PUBLIC_HOST")]
    pub public_host: Option<String>,
    #[env("REVERB_SERVER_PATH")]
    pub server_path: Option<String>,
    /// The public app key that clients connect with.
    #[env("REVERB_APP_KEY")]
    pub app_key: Option<String>,
}

#[derive(Clone, Section)]
pub struct ChangeFeedConfig {
    /// `einundzwanzig.change_log.prune_days`: how long a change stays in the feed.
    #[env("CHANGE_LOG_PRUNE_DAYS", default = 30)]
    pub prune_days: u32,
    /// `einundzwanzig.webhooks.require_approval`: new subscriptions wait for an admin.
    #[env("WEBHOOKS_REQUIRE_APPROVAL", default = true)]
    pub webhooks_require_approval: bool,
}
