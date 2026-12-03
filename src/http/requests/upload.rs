//! The image rules of the PHP app's `UploadMediaRequest` and of the Livewire forms' logo fields:
//! `image|mimes:jpeg,png,webp,avif|max:5120|dimensions:max_width=4000,max_height=4000`.

use laravel::http::UploadedFile;

use crate::localization::trans_with;
use crate::php::validate::{Validator, attribute_name};

/// `image`: what Symfony guesses the extension to be from the contents.
const IMAGE: &[&str] = &["jpeg", "png", "gif", "bmp", "webp", "avif", "heic", "heif"];
const MIMES: &[&str] = &["jpeg", "png", "webp", "avif"];
const MAX_KILOBYTES: u64 = 5120;
const MAX_SIDE: u32 = 4000;

/// The upload under `field`; `required` decides whether a missing one fails. Every rule runs, so a
/// file can collect several messages, as in Laravel without `bail`.
pub async fn validate(
    errors: &mut Validator<'_>,
    field: &str,
    file: Option<&UploadedFile>,
    required: bool,
) -> laravel::Result<()> {
    let attribute = attribute_name(field).await?;
    let attribute = [("attribute", attribute.as_str())];
    let Some(file) = file else {
        if required {
            errors.add(field, trans_with("validation.required", &attribute).await?);
        }
        return Ok(());
    };

    let extension = file.extension().map(|extension| match extension {
        "jpg" => "jpeg",
        other => other,
    });
    let is = |list: &[&str]| extension.is_some_and(|extension| list.contains(&extension));

    if !is(IMAGE) {
        errors.add(field, trans_with("validation.image", &attribute).await?);
    }
    if !is(MIMES) {
        let values = MIMES.join(", ");
        let replace = [attribute[0], ("values", values.as_str())];
        errors.add(field, trans_with("validation.mimes", &replace).await?);
    }
    if file.size() as f64 / 1024.0 > MAX_KILOBYTES as f64 {
        let max = MAX_KILOBYTES.to_string();
        let replace = [attribute[0], ("max", max.as_str())];
        errors.add(field, trans_with("validation.max.file", &replace).await?);
    }
    let fits = image::ImageReader::open(file.path())
        .and_then(|reader| reader.with_guessed_format())
        .ok()
        .and_then(|reader| reader.into_dimensions().ok())
        .is_some_and(|(width, height)| width <= MAX_SIDE && height <= MAX_SIDE);
    if !fits {
        errors.add(field, trans_with("validation.dimensions", &attribute).await?);
    }

    Ok(())
}
