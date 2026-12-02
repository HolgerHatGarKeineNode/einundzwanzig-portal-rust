use laravel::prelude::*;
use laravel::view::Html;

/// A redirect carrying the HTML page Symfony's `RedirectResponse` sends with every redirect of
/// the PHP app. The framework's `Redirect` answers without a body or `Content-Type`.
pub struct RedirectPage {
    status: StatusCode,
    target: String,
}

impl RedirectPage {
    /// A `302 Found` to `target`, which stays as given: relative targets stay relative.
    pub fn to(target: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FOUND,
            target: target.into(),
        }
    }

    /// A `301 Moved Permanently`, as `Route::redirect(.., 301)` sends.
    pub fn permanent(target: impl Into<String>) -> Self {
        Self {
            status: StatusCode::MOVED_PERMANENTLY,
            target: target.into(),
        }
    }
}

impl IntoResponse for RedirectPage {
    fn into_response(self) -> Response {
        // Defence in depth: whatever a caller builds the target from, the redirect stays on this
        // site and can't split the header. A target that breaks this is a bug, so it fails closed.
        if !stays_on_site(&self.target) {
            tracing::error!(location = %self.target.escape_debug(), "refused a redirect off this site");
            return laravel::abort_with(500, "").into_response();
        }

        let url = crate::php::htmlspecialchars(&self.target);
        let page = format!(
            "<!DOCTYPE html>\n<html>\n    <head>\n        <meta charset=\"UTF-8\" />\n        <meta http-equiv=\"refresh\" content=\"0;url='{url}'\" />\n\n        <title>Redirecting to {url}</title>\n    </head>\n    <body>\n        Redirecting to <a href=\"{url}\">{url}</a>.\n    </body>\n</html>"
        );

        Response::new(Html::raw(page))
            .with_status(self.status)
            .with_header("location", self.target)
    }
}

/// A relative target that a browser resolves against this site, or an absolute one under the
/// application URL. `//host` and `/\host` are network paths to another host.
pub fn stays_on_site(target: &str) -> bool {
    if target.chars().any(char::is_control)
        || target.starts_with([' ', '\\'])
        || target.starts_with("//")
        || target.starts_with("/\\")
    {
        return false;
    }
    let has_scheme = target.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    });
    if !has_scheme {
        return true;
    }

    let origin = crate::http::url::to("/");
    let origin = origin.trim_end_matches('/');
    target == origin || target.starts_with(&format!("{origin}/"))
}
