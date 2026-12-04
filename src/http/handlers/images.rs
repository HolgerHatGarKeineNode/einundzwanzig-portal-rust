use laravel::http::File;
use laravel::prelude::*;
use laravel::storage::{self, NotFound};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::config::services::ImageConfig;
use crate::images::Manipulation;
use crate::php;

/// Sources and cached results above this size aren't read; the portal's logos are far smaller.
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

#[laravel::query]
pub struct GlideParameters {
    w: Option<Value>,
    h: Option<Value>,
    fit: Option<Value>,
    dpr: Option<Value>,
    fm: Option<Value>,
    q: Option<Value>,
}

/// `GET /img/{path}`: a file below `public/img` as it is, since OLD's web server answered those
/// before the PHP route ran; any other path is a stored picture, as for [`show_stored`].
pub async fn show(
    Params(path): Params<String>,
    Query(parameters): Query<GlideParameters>,
) -> laravel::Result<Response> {
    let public = laravel::config().app.public_path(format!("img/{path}"));
    if routable(&path) && public.is_file() {
        return Ok(File::new(public).into_response());
    }
    resized(path, parameters).await
}

/// `GET /img-public/{path}`: the PHP app's `ImageController`, a stored picture resized by its
/// Glide parameters, cached in `storage/app/private/.cache` and kept by clients for a year.
pub async fn show_stored(
    Params(path): Params<String>,
    Query(parameters): Query<GlideParameters>,
) -> laravel::Result<Response> {
    resized(path, parameters).await
}

fn routable(path: &str) -> bool {
    !path.is_empty()
        && !path.contains("..")
        && path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-/".contains(&byte))
}

async fn resized(path: String, parameters: GlideParameters) -> laravel::Result<Response> {
    if !routable(&path) {
        return Err(laravel::abort(404));
    }

    let manipulation = Manipulation {
        w: php::query_string(parameters.w.as_ref()),
        h: php::query_string(parameters.h.as_ref()),
        fit: php::query_string(parameters.fit.as_ref()),
        dpr: php::query_string(parameters.dpr.as_ref()),
        fm: php::query_string(parameters.fm.as_ref()),
        q: php::query_string(parameters.q.as_ref()),
    };
    let cached = format!(".cache/{}", hex::encode(Sha256::digest(manipulation.cache_key(&path))));

    let cache = storage::disk("local")?;
    let encoded = match cache.get_with_limit(&cached, MAX_FILE_BYTES).await {
        Ok(encoded) => encoded.to_vec(),
        Err(error) if error.is::<NotFound>() => {
            let source = read_source(&path).await?;
            let encoded = tokio::task::spawn_blocking(move || manipulation.apply(&source)).await??;
            cache.put(&cached, encoded.as_slice()).await?;
            encoded
        }
        Err(error) => return Err(error),
    };
    let mime = image::guess_format(&encoded).map_or("application/octet-stream", |format| format.to_mime_type());

    Ok(encoded
        .with_header("content-type", mime)
        .with_header("cache-control", "max-age=31536000, public"))
}

/// The picture at `path` below the configured source root; a missing one is a `404`.
async fn read_source(path: &str) -> laravel::Result<Vec<u8>> {
    let config = laravel::config();
    let root = config
        .section::<ImageConfig>()
        .source_root
        .clone()
        .filter(|root| !root.is_empty())
        .unwrap_or_else(|| config.app.storage_path("app").to_string_lossy().into_owned());

    match storage::build(laravel::config::filesystems::LocalDisk::new(root))?
        .get_with_limit(path, MAX_FILE_BYTES)
        .await
    {
        Ok(source) => Ok(source.to_vec()),
        Err(error) if error.is::<NotFound>() || error.is::<storage::InvalidPath>() => Err(laravel::abort(404)),
        Err(error) => Err(error),
    }
}
