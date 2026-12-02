pub mod guards;
pub mod handlers;
pub mod middleware;

/// An absolute URL like `url::to`, but always `https` in production, as the PHP app's
/// `URL::forceScheme('https')` makes its route and asset URLs. The framework has no forced
/// scheme (urls.md); trusting the proxy instead (middleware.md, "Trusting proxies") is P2's
/// trusted-proxy item.
pub fn secure_url(path: &str) -> String {
    let url = laravel::url::to(path);

    match url.strip_prefix("http://") {
        Some(rest) if laravel::config().app.env.is_production() => format!("https://{rest}"),
        _ => url,
    }
}
