use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::meetup_privacy_hint;
use crate::http::pages::AuthUser;
use crate::localization::{self, Domain, languages::FALLBACK_LANG_COUNTRY};
use crate::models::User;
use crate::{board, tags};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let session = request.session().ok();
        let (user, can, privacy_hint) = match request.user::<User>().await? {
            Some(user) => (
                Some(AuthUser::of(&user).await?),
                // Shows the editorial and board links; each page checks its gate itself.
                Some(json!({ "moderateTags": tags::is_editor(&user), "reviewWebhooks": board::allows(&user) })),
                meetup_privacy_hint::shows_for(&user)
                    .await?
                    .then(|| json!({ "dismissUrl": crate::http::url::to("meetup-privacy-hint") })),
            ),
            None => (None, None, None),
        };
        let country = request
            .route("country")
            .map_or_else(|| Domain::current().country, str::to_lowercase);
        let lang_country = session
            .as_ref()
            .and_then(|session| session.get::<String>("lang_country"))
            .unwrap_or_else(|| FALLBACK_LANG_COUNTRY.to_owned());
        let translations = localization::frontend::shared().await?;

        Ok(props! {
            appName => laravel::config().app.name.clone(),
            status => session.as_ref().and_then(|session| session.get::<String>("status")),
            auth => props! { user => user, can => can },
            meetupPrivacyHint => privacy_hint,
            country => country,
            locale => localization::locale(),
            langCountry => lang_country,
            translations => inertia::once(async move || Value::clone(&translations.lines)).once_as(translations.cache_key),
            // The intended URL is remembered by `redirect_guests` when a guest opens a protected page.
            loginUrl => crate::http::url::to("login"),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
