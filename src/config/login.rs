use laravel::config::Section;

/// Switches of the passwordless sign-ins (docs/security/login-transition.md).
#[derive(Clone, Section)]
pub struct LoginConfig {
    /// Whether the app sign-ins refuse an event whose NIP-42 `relay` tag names a host other than
    /// the portal's own. Off, such an event is only logged as `mobile_token_relay_tag`.
    #[env("MOBILE_TOKEN_REJECT_FOREIGN_RELAY", default = false)]
    pub mobile_token_reject_foreign_relay: bool,
}
