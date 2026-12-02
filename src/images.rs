//! Image resizing as the PHP app's `league/glide` 4.1 with Intervention's GD driver did it for
//! `/img`: EXIF orientation, then `w`, `h`, `dpr` and `fit`, then `fm` and `q`. The framework has no
//! image processing, so the `image` crate decodes, resamples and encodes; its WebP encoder is
//! lossless, which yields the same pixels as Glide's lossy one at a larger size.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};

/// Glide's `Size` limit in the PHP app: a result never holds more pixels than 2000 × 2000.
const MAX_PIXELS: f64 = 2000.0 * 2000.0;
const DEFAULT_QUALITY: u8 = 85;
const FILTER: FilterType = FilterType::CatmullRom;

/// The Glide parameters `/img` reads from its query string.
#[derive(Default)]
pub struct Manipulation {
    pub w: String,
    pub h: String,
    pub fit: String,
    pub dpr: String,
    pub fm: String,
    pub q: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// `fm` names a format Glide rejects, or one it accepts that this port can't encode.
    #[error("unsupported image format `{0}`")]
    Format(String),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl Manipulation {
    /// A stable name for the result, to cache it under.
    pub fn cache_key(&self, path: &str) -> String {
        let Self { w, h, fit, dpr, fm, q } = self;
        format!("{path}?w={w}&h={h}&fit={fit}&dpr={dpr}&fm={fm}&q={q}")
    }

    /// The image in `source`, manipulated and encoded.
    pub fn apply(&self, source: &[u8]) -> Result<Vec<u8>, Error> {
        let reader = ImageReader::new(Cursor::new(source)).with_guessed_format()?;
        let origin = reader.format();
        let mut decoder = reader.into_decoder()?;
        let orientation = decoder.orientation()?;
        let mut image = DynamicImage::from_decoder(decoder)?;
        image.apply_orientation(orientation);

        let format = self.format(origin)?;
        let image = self.resize(image);

        let mut encoded = Vec::new();
        match format {
            ImageFormat::WebP if image.color().has_alpha() => image
                .to_rgba8()
                .write_with_encoder(WebPEncoder::new_lossless(&mut encoded))?,
            ImageFormat::WebP => image
                .to_rgb8()
                .write_with_encoder(WebPEncoder::new_lossless(&mut encoded))?,
            ImageFormat::Jpeg => image
                .to_rgb8()
                .write_with_encoder(JpegEncoder::new_with_quality(&mut encoded, self.quality()))?,
            ImageFormat::Gif => image.to_rgba8().write_to(&mut Cursor::new(&mut encoded), format)?,
            _ => image.write_to(&mut Cursor::new(&mut encoded), format)?,
        }

        Ok(encoded)
    }

    /// `Encoder::getFormat`: `fm`, else the source's format if Glide writes it, else JPEG.
    fn format(&self, origin: Option<ImageFormat>) -> Result<ImageFormat, Error> {
        match self.fm.as_str() {
            "" => Ok(match origin {
                Some(format @ (ImageFormat::WebP | ImageFormat::Png | ImageFormat::Gif)) => format,
                _ => ImageFormat::Jpeg,
            }),
            "webp" => Ok(ImageFormat::WebP),
            "jpg" | "pjpg" => Ok(ImageFormat::Jpeg),
            "png" => Ok(ImageFormat::Png),
            "gif" => Ok(ImageFormat::Gif),
            other => Err(Error::Format(other.to_owned())),
        }
    }

    /// `Encoder::getQuality`.
    fn quality(&self) -> u8 {
        crate::php::numeric(&self.q)
            .filter(|quality| (0.0..=100.0).contains(quality))
            .map_or(DEFAULT_QUALITY, |quality| quality as u8)
            .max(1)
    }

    /// `Size::run`.
    fn resize(&self, image: DynamicImage) -> DynamicImage {
        let (source_width, source_height) = (image.width(), image.height());
        let (width, height) = match (dimension(&self.w), dimension(&self.h)) {
            (None, None) => (source_width, source_height),
            (Some(width), None) => (width, scaled(width, source_height, source_width)),
            (None, Some(height)) => (scaled(height, source_width, source_height), height),
            (Some(width), Some(height)) => (width, height),
        };
        let dpr = crate::php::numeric(&self.dpr)
            .filter(|dpr| (0.0..=8.0).contains(dpr))
            .unwrap_or(1.0);
        let (mut width, mut height) = ((f64::from(width) * dpr).round(), (f64::from(height) * dpr).round());
        if width * height > MAX_PIXELS {
            let shrink = (width * height / MAX_PIXELS).sqrt();
            (width, height) = (width / shrink, height / shrink);
        }
        let (width, height) = (width as u32, height as u32);

        let fit = Fit::parse(&self.fit);
        let zoomed = matches!(fit, Fit::Crop(_, _, zoom) if zoom != 1.0);
        if width == 0 || height == 0 || (width == source_width && height == source_height && !zoomed) {
            return image;
        }

        match fit {
            Fit::Contain => image.resize(width, height, FILTER),
            Fit::Max if source_width <= width && source_height <= height => image,
            Fit::Max => image.resize(width, height, FILTER),
            Fit::Stretch => image.resize_exact(width, height, FILTER),
            Fit::Fill { upscale } => pad(&image, width, height, upscale),
            Fit::Cover(x, y) => cover(&image, width, height, x, y),
            Fit::Crop(x, y, zoom) => focal_crop(&image, width, height, (x, y, zoom)),
        }
    }
}

/// `Size::getFit` with the anchor `getCrop` and `runCoverResize` read from it.
#[derive(Clone, Copy)]
enum Fit {
    Contain,
    Max,
    Stretch,
    Fill {
        upscale: bool,
    },
    /// Cover the box and cut what sticks out, anchored at a position in percent.
    Cover(u32, u32),
    /// Cover the box around a focal point in percent, zoomed in by a factor.
    Crop(u32, u32, f64),
}

impl Fit {
    fn parse(fit: &str) -> Self {
        const POSITIONS: [(&str, u32, u32); 9] = [
            ("top-left", 0, 0),
            ("top", 50, 0),
            ("top-right", 100, 0),
            ("left", 0, 50),
            ("center", 50, 50),
            ("right", 100, 50),
            ("bottom-left", 0, 100),
            ("bottom", 50, 100),
            ("bottom-right", 100, 100),
        ];
        match fit {
            "max" => return Self::Max,
            "stretch" => return Self::Stretch,
            "fill" => return Self::Fill { upscale: false },
            "fill-max" => return Self::Fill { upscale: true },
            "crop" | "cover" => return Self::Cover(50, 50),
            _ => {}
        }

        let position = fit.strip_prefix("crop-").or_else(|| fit.strip_prefix("cover-"));
        if let Some((_, x, y)) = position.and_then(|position| POSITIONS.iter().find(|(name, ..)| *name == position)) {
            return Self::Cover(*x, *y);
        }
        match fit.strip_prefix("crop-").map(focal_point) {
            Some(Some((x, y, zoom))) => Self::Crop(x, y, zoom),
            Some(None) => Self::Cover(50, 50),
            None => Self::Contain,
        }
    }
}

/// `crop-{x}-{y}[-{zoom}]` with each part at most 100; anything else crops the centre.
fn focal_point(point: &str) -> Option<(u32, u32, f64)> {
    let mut parts = point.splitn(3, '-');
    let x: u32 = parts.next()?.parse().ok()?;
    let y: u32 = parts.next()?.parse().ok()?;
    let zoom: f64 = parts.next().map_or(Some(1.0), |zoom| zoom.parse().ok())?;

    (x <= 100 && y <= 100 && zoom <= 100.0).then_some((x, y, zoom))
}

/// `(int) $value` read as a size, which only counts when positive.
fn dimension(value: &str) -> Option<u32> {
    let value = crate::php::trim(value);
    let digits = value.bytes().take_while(u8::is_ascii_digit).count();
    value[..digits].parse::<u32>().ok().filter(|size| *size > 0)
}

fn scaled(size: u32, numerator: u32, denominator: u32) -> u32 {
    (f64::from(size) * f64::from(numerator) / f64::from(denominator)).round() as u32
}

/// Intervention's `cover`: scale until the box is covered, then cut at the anchor.
fn cover(image: &DynamicImage, width: u32, height: u32, x: u32, y: u32) -> DynamicImage {
    let ratio = (f64::from(width) / f64::from(image.width())).max(f64::from(height) / f64::from(image.height()));
    let resized = image.resize_exact(
        ((f64::from(image.width()) * ratio).round() as u32).max(width),
        ((f64::from(image.height()) * ratio).round() as u32).max(height),
        FILTER,
    );
    let left = (resized.width() - width) * x / 100;
    let top = (resized.height() - height) * y / 100;

    resized.crop_imm(left, top, width, height)
}

/// `Size::runCropResize`.
fn focal_crop(image: &DynamicImage, width: u32, height: u32, (x, y, zoom): (u32, u32, f64)) -> DynamicImage {
    let (source_width, source_height) = (f64::from(image.width()), f64::from(image.height()));
    let (width_f, height_f) = (f64::from(width), f64::from(height));
    let (resize_width, resize_height) = if height_f > width_f * (source_height / source_width) {
        (height_f * (source_width / source_height), height_f)
    } else {
        (width_f, width_f * (source_height / source_width))
    };
    let resized = image.resize_exact(
        (resize_width * zoom).ceil() as u32,
        (resize_height * zoom).ceil() as u32,
        FILTER,
    );

    let offset = |size: u32, percent: u32, wanted: u32| {
        let offset = (f64::from(size) * f64::from(percent) / 100.0 - f64::from(wanted) / 2.0) as i64;
        offset.min(i64::from(size) - i64::from(wanted)).max(0) as u32
    };
    let (left, top) = (offset(resized.width(), x, width), offset(resized.height(), y, height));

    resized.crop_imm(left, top, width, height)
}

/// Intervention's `contain`/`containDown`: fit inside the box, centred on a transparent canvas.
fn pad(image: &DynamicImage, width: u32, height: u32, upscale: bool) -> DynamicImage {
    let fits = image.width() <= width && image.height() <= height;
    let inner = if fits && !upscale {
        image.clone()
    } else {
        image.resize(width, height, FILTER)
    };

    let mut canvas = RgbaImage::new(width, height);
    let left = i64::from((width - inner.width().min(width)) / 2);
    let top = i64::from((height - inner.height().min(height)) / 2);
    image::imageops::overlay(&mut canvas, &inner.to_rgba8(), left, top);

    DynamicImage::ImageRgba8(canvas)
}
