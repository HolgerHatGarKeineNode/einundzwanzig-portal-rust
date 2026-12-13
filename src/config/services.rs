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
    /// The PEM private key the OAuth server signs access tokens with, read the same way from
    /// `PASSPORT_PRIVATE_KEY` or `storage/oauth-private.key`.
    #[env("PASSPORT_PRIVATE_KEY")]
    pub private_key: Option<String>,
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
    /// The relays that stand in for the publishing key's NIP-65 outbox and inbox while no relay
    /// answers with its relay list (see [`crate::nostr::outbox`]), and that are asked for it.
    #[env("NOSTR_RELAYS", separator = ",")]
    pub relays: Option<Vec<String>>,
    /// The calendar's signing key, `nsec1…` or hex. Never printed; `nostr:whoami` shows its npub.
    #[env("NOSTR_PUBLISHER_NSEC")]
    pub publisher_key: Option<String>,
    /// How many relays must accept a calendar event before it counts as published.
    #[env("NOSTR_PUBLISH_QUORUM")]
    pub publish_quorum: Option<String>,
    /// How many days ahead the calendar reaches: later dates are neither published nor listed.
    #[env("NOSTR_CALENDAR_HORIZON_DAYS")]
    pub calendar_horizon_days: Option<String>,
    /// The relays the link-identity wizard reads a kind-0 profile from.
    #[env("NOSTR_PROFILE_RELAYS", separator = ",")]
    pub profile_relays: Option<Vec<String>>,
    /// The relays `FetchNostrProfileJob` reads kind-0 profiles from.
    #[env("NOSTR_PROFILE_SYNC_RELAYS", separator = ",")]
    pub profile_sync_relays: Option<Vec<String>>,
    /// The key of the kind-1 announcements, a separate identity that `noscl` kept in its own
    /// config file in the PHP app.
    #[env("NOSTR_NOTE_NSEC")]
    pub note_key: Option<String>,
    /// The relays of the kind-1 announcements, which `noscl` kept in the same file.
    #[env("NOSTR_NOTE_RELAYS", separator = ",")]
    pub note_relays: Option<Vec<String>>,
    /// Directories that keep everyone's NIP-65 relay list, asked for it besides `NOSTR_RELAYS`.
    #[env("NOSTR_INDEXER_RELAYS", separator = ",")]
    pub indexer_relays: Option<Vec<String>>,
}

impl NostrConfig {
    /// The PHP config's `array_filter(array_map('trim', explode(',', ..)))` over its default,
    /// without nostr.einundzwanzig.space: a paid relay the portal is not meant to use (owner,
    /// 2026-12-13); it refused every event with "NIP-05 verification needed".
    pub fn relays(&self) -> Vec<String> {
        relay_list(
            &self.relays,
            &[
                "wss://nos.lol",
                "wss://relay.primal.net",
                "wss://relay.damus.io",
                "wss://nostr.mom",
                "wss://relay.nostr.net",
                "wss://offchain.pub",
            ],
        )
    }

    /// `NostrRelays::all`: the configured relays, each URL in one spelling and once.
    pub fn publish_relays(&self) -> Vec<String> {
        crate::nostr::relay::normalise_list(&self.relays())
    }

    /// Where a key's NIP-65 relay list is looked up: the configured relays and the indexers.
    pub fn lookup_relays(&self) -> Vec<String> {
        let indexers = relay_list(
            &self.indexer_relays,
            &["wss://purplepag.es", "wss://indexer.coracle.social"],
        );
        crate::nostr::relay::normalise_list(&[self.relays(), indexers].concat())
    }

    /// The public key of `NOSTR_PUBLISHER_NSEC`, when it is set and valid.
    pub fn publisher(&self) -> Option<nostr::key::PublicKey> {
        let secret = crate::php::truthy(self.publisher_key.as_deref())?;
        crate::nostr::event::parse_keys(secret).map(|keys| keys.public_key())
    }

    /// `NostrRelays::quorum`: the configured quorum, at least one and at most every relay.
    pub fn quorum(&self, relays: usize) -> usize {
        let configured = self.publish_quorum.as_deref().map_or(2, crate::php::int_cast);
        let relays = i64::try_from(relays).unwrap_or(i64::MAX);

        usize::try_from(configured.min(relays).max(1)).unwrap_or(1)
    }

    /// `NostrCalendarHorizon::days`: a year unless configured, and never less than a day.
    pub fn horizon_days(&self) -> i64 {
        self.calendar_horizon_days
            .as_deref()
            .map_or(365, crate::php::int_cast)
            .max(1)
    }

    /// The three relays `fetchNostrProfileMetadata` asked.
    pub fn profile_relays(&self) -> Vec<String> {
        relay_list(
            &self.profile_relays,
            &["wss://nos.lol", "wss://relay.damus.io", "wss://relay.primal.net"],
        )
    }

    /// The one relay `FetchNostrProfileJob` asked.
    pub fn profile_sync_relays(&self) -> Vec<String> {
        relay_list(&self.profile_sync_relays, &["wss://nos.lol"])
    }

    /// The four relays production's `noscl` published the latest announcement to, widened by
    /// those the twenty-one-esports league publishes to from production. All of them answered a
    /// REQ from the portal's server three times out of three on 2026-12-04; relay.damus.io is
    /// left out (one failed handshake there, and it answered the league's server with 403), and
    /// so is the paid nostr.einundzwanzig.space (see [`Self::relays`]).
    pub fn note_relays(&self) -> Vec<String> {
        relay_list(
            &self.note_relays,
            &[
                "wss://relay.primal.net",
                "wss://nos.lol",
                "wss://nostr.mom",
                "wss://relay.ditto.pub",
                "wss://relay.snort.social",
                "wss://offchain.pub",
            ],
        )
    }
}

fn relay_list(configured: &Option<Vec<String>>, default: &[&str]) -> Vec<String> {
    configured
        .clone()
        .unwrap_or_else(|| default.iter().map(|relay| (*relay).to_owned()).collect())
        .iter()
        .map(|relay| crate::php::trim(relay).to_owned())
        .filter(|relay| !relay.is_empty())
        .collect()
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
