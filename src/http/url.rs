//! Absolute URLs as the PHP app builds them. The framework derives the scheme and host of both
//! kinds from the request, so a client's `X-Forwarded-*` headers reach them.

/// `laravel::url::to`, but `https` in production whatever the request says, as the PHP app's
/// `URL::forceScheme('https')` makes it. The framework has no forced scheme (urls.md,
/// "Configuration").
pub fn to(path: &str) -> String {
    let url = laravel::url::to(path);

    match url.strip_prefix("http://") {
        Some(rest) if laravel::config().app.env.is_production() => format!("https://{rest}"),
        _ => url,
    }
}

/// A file's URL on the `public` disk under `APP_URL`, as the PHP disk's
/// `'url' => env('APP_URL').'/storage'` builds it. A local disk has no absolute base URL, and
/// `Disk::url` puts the request's origin in front of its mount (filesystem.md, "File URLs").
pub async fn public_storage(path: &str) -> laravel::Result<String> {
    let url = laravel::storage::disk("public")?.url(path).await?;
    let path = url
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|slash| &rest[slash..]))
        .unwrap_or_default();

    Ok(format!("{}{path}", laravel::config().app.url))
}
