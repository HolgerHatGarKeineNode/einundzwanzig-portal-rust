use laravel::config::Section;

/// The PHP app's `einundzwanzig.change_log.enabled` and `scramble.info.version`.
#[derive(Clone, Section)]
pub struct ChangeLogConfig {
    /// The kill switch for recording changes.
    #[env("CHANGE_LOG_ENABLED", default = true)]
    pub enabled: bool,
    /// The API version every change names.
    #[env("API_VERSION", default = "2.0.0")]
    pub api_version: String,
}
