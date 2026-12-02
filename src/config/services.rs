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
