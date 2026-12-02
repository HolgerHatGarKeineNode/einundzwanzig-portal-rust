use laravel::config::Section;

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
    /// The PEM contents of the PHP app's `storage/oauth-public.key`, as Passport reads it from the same variable.
    #[env("PASSPORT_PUBLIC_KEY")]
    pub public_key: Option<String>,
}
