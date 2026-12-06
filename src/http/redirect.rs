use laravel::prelude::*;

/// A `302 Found` to `target`, which stays as given (relative targets stay relative).
///
/// Defence in depth: whatever a caller builds the target from, the redirect stays on this site and
/// can't split the header; the framework's `Redirect` checks neither. A target that breaks this is
/// a bug, so it fails closed with a `500`.
pub fn on_site(target: impl Into<String>) -> laravel::Result<Redirect> {
    let target = target.into();
    if !stays_on_site(&target) {
        tracing::error!(location = %target.escape_debug(), "refused a redirect off this site");
        return Err(laravel::abort_with(500, ""));
    }

    Ok(Redirect::to(target))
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
