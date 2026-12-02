use laravel::config::Section;

/// The PHP app's `app.locale` and `app.fallback_locale`, read from the same variables.
#[derive(Clone, Section)]
pub struct Localization {
    #[env("APP_LOCALE", default = "de")]
    pub locale: String,
    #[env("APP_FALLBACK_LOCALE", default = "en")]
    pub fallback_locale: String,
}
