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
