//! The settings pages (`livewire/settings/*`): profile with timezone and account deletion,
//! appearance, password, personal API tokens, linking a Nostr identity, and outbound webhooks.

pub mod api_tokens;
pub mod appearance;
pub mod identity_proof;
pub mod link_identity;
pub mod password;
pub mod profile;
pub mod timezone;
pub mod webhooks;

use serde::Serialize;

use crate::http::pages::Visit;

/// `components/settings/layout.blade.php`: every item under the chosen language's country, not
/// the country in the URL.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsNav {
    profile: String,
    appearance: String,
    api_tokens: String,
    webhooks: String,
    link_identity: String,
}

impl SettingsNav {
    pub fn of(visit: &Visit) -> Self {
        let url = |page: &str| settings_url(visit, page);

        Self {
            profile: url("profile"),
            appearance: url("appearance"),
            api_tokens: url("api-tokens"),
            webhooks: url("webhooks"),
            link_identity: url("link-identity"),
        }
    }
}

/// A settings page under the chosen language's country.
pub fn settings_url(visit: &Visit, page: &str) -> String {
    crate::http::url::to(&format!(
        "{}/settings/{page}",
        crate::php::route_parameter(&visit.session_country())
    ))
}
