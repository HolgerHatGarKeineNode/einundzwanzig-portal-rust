use std::io::Cursor;
use std::path::PathBuf;

use image::{ImageFormat, Rgb, RgbImage};
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;

fn source_root() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("image-sources")
}

fn app_with_image_sources() -> Application {
    app::testing::configure()
        .with_env("IMAGE_SOURCE_ROOT", source_root().to_string_lossy().as_ref())
        .create()
}

/// A 40 × 20 PNG, red on the left half and blue on the right, stored below the source root.
fn store_source(name: &str) -> String {
    let image = RgbImage::from_fn(40, 20, |x, _| if x < 20 { Rgb([255, 0, 0]) } else { Rgb([0, 0, 255]) });
    let path = source_root().join("fixtures").join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save_with_format(&path, ImageFormat::Png).unwrap();

    format!("fixtures/{name}")
}

/// The one result in the cache, which is what the response sent.
async fn cached() -> laravel::Result<(ImageFormat, image::DynamicImage)> {
    let cache = storage::disk("local")?;
    let files: Vec<String> = cache.files(".cache").try_collect().await?;
    assert_eq!(files.len(), 1, "cached results: {files:?}");
    let bytes = cache.get(&files[0]).await?;

    let reader = image::ImageReader::new(Cursor::new(bytes.to_vec())).with_guessed_format()?;
    Ok((reader.format().expect("an image"), reader.decode()?))
}

#[laravel::test(app = app_with_image_sources)]
async fn a_cropped_webp_covers_the_box_from_the_centre(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let path = store_source("crop.png");

    app.get(format!("/img/{path}?w=10&h=10&fit=crop&fm=webp"))
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp")
        .assert_header("cache-control", "max-age=31536000, public");

    let (format, picture) = cached().await?;
    assert_eq!(format, ImageFormat::WebP);
    let picture = picture.to_rgb8();
    assert_eq!(picture.dimensions(), (10, 10));
    assert!(picture.get_pixel(0, 5)[0] > 200, "left edge is red");
    assert!(picture.get_pixel(9, 5)[2] > 200, "right edge is blue");

    // Served from the cache once the source is gone.
    std::fs::remove_file(source_root().join(&path))?;
    app.get(format!("/img-public/{path}?w=10&h=10&fit=crop&fm=webp"))
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp");

    Ok(())
}

#[laravel::test(app = app_with_image_sources)]
async fn without_a_fit_the_picture_keeps_its_proportions_and_format(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let path = store_source("contain.png");

    app.get(format!("/img/{path}?w=10&h=10"))
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    let (format, picture) = cached().await?;
    assert_eq!(format, ImageFormat::Png);
    assert_eq!((picture.width(), picture.height()), (10, 5));

    Ok(())
}

#[laravel::test(app = app_with_image_sources)]
async fn missing_and_escaping_paths_are_not_found(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let path = store_source("present.png");
    // Two dots anywhere refuse the path, as `str_contains($path, '..')` did, not only a `..` segment.
    let dotted = store_source("two..dots.png");

    for target in [
        "/img/fixtures/absent.png?w=10".to_owned(),
        format!("/img/fixtures/../{path}"),
        format!("/img/{dotted}"),
        "/img/fixtures/na%20me.png".to_owned(),
        "/img-public/fixtures/absent.png".to_owned(),
    ] {
        app.get(&target)
            .header("accept", "application/json")
            .await
            .assert_not_found();
    }

    Ok(())
}
