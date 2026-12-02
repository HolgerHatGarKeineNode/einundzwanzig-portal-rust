"""Raster image comparison and the image fixtures for /img and /img-public.

Why not bytes: OLD re-encodes through Glide + GD (lossy WebP, GD's resampler); NEW
re-encodes with its own encoder and resampler. Equal pictures differ in every byte.
What is compared instead, per response pair whose content types are both raster
images (image/*, not SVG):

  $image.format  container detected from the bytes (Pillow), e.g. WEBP != PNG
  $image.frames  frame count (an animation must not collapse to one frame)
  $image.size    pixel dimensions after EXIF orientation, exact
  $image.pixels  tolerance check on the oriented, premultiplied RGBA pixels:
                 mean absolute difference over all pixels and channels
                 <= MAD_THRESHOLD (0..255 scale), AND the share of pixels whose
                 largest channel difference exceeds OUTLIER_DELTA <= OUTLIER_SHARE.

Status, Content-Type and Cache-Control stay strict header comparisons (diff.py).

Thresholds, measured 2026-12-02 on the five fixtures below (selftest run
20261202T064037Z, OLD's real Glide output for w=900&h=900&fit=crop&fm=webp, OLD-a and
OLD-b byte-identical). Stand-in for "a correct NEW with another encoder and
resampler": Pillow, EXIF transpose, cover-resize, centre crop, encoded three ways
(Lanczos lossless, bicubic q80, bilinear q75). Against OLD that stays at
MAD 0.55-1.28 and outliers 0.000-0.039 % (worst: small.jpg, the upscaled one).
Real defects, same fixtures: crop anchored top-left instead of centre MAD 27.0-36.2
(outliers 20-37 %), stretch instead of crop MAD 16.5-22.0 (11-16 %), EXIF rotation
ignored on rotated.jpg MAD 54.7 (87 %). (On the square alpha.png and on files without
EXIF those defects are no-ops by construction.) MAD_THRESHOLD = 3.0 is 2.3x the
worst noise and 5.5x below the smallest defect; OUTLIER_SHARE = 1 % is 25x the worst
noise. The outlier rule catches a defect confined to a small region (e.g. a lost
logo corner), which the mean alone would average away; the mean rule catches a
small shift of every pixel (colour transform), which has no outliers. Re-measure
with a selftest capture when the fixtures or OLD's image stack change.
"""

from __future__ import annotations

import datetime as dt
import io
import os
import shutil

MAD_THRESHOLD = 3.0
OUTLIER_DELTA = 64
OUTLIER_SHARE = 0.01

NORMALIZATIONS = {
    "image-tolerance": f"raster image bodies (image/*, not SVG) compared by format, frame count, oriented pixel "
                       f"size (exact) and pixels: mean absolute difference <= {MAD_THRESHOLD} on 0..255 and at "
                       f"most {OUTLIER_SHARE:.0%} of pixels off by more than {OUTLIER_DELTA}; bytes differ by "
                       f"design (re-encoding), thresholds measured in lib/images.py",
}

# Glide parameters OLD generates (einundzwanzig-portal app/Models/Meetup.php logoSquare():
# url()->route('img', ['path' => $path, 'w' => 900, 'h' => 900, 'fit' => 'crop', 'fm' => 'webp'])),
# in that order. It is the only URL builder for /img; /img-public has none in OLD's code.
OLD_GLIDE_PARAMS = (("w", "900"), ("h", "900"), ("fit", "crop"), ("fm", "webp"))

FIXTURE_PREFIX = "parity-fixtures-"
FIXTURE_NAMES = ("landscape.png", "small.jpg", "alpha.png", "rotated.jpg", "photo.webp")


def is_raster(content_type: str) -> bool:
    ct = (content_type or "").lower()
    return ct.startswith("image/") and "svg" not in ct


def _decode(data: bytes):
    from PIL import Image, ImageOps

    im = Image.open(io.BytesIO(data))
    fmt, frames = im.format, getattr(im, "n_frames", 1)
    im.load()
    im = ImageOps.exif_transpose(im)
    return fmt, frames, im.convert("RGBA").convert("RGBa")


def pixel_stats(a, b):
    """(mean absolute difference, share of pixels whose largest channel difference > OUTLIER_DELTA)."""
    from PIL import ImageChops, ImageStat

    delta = ImageChops.difference(a, b)
    mad = sum(ImageStat.Stat(delta).mean) / len(delta.getbands())
    bands = delta.split()
    largest = bands[0]
    for band in bands[1:]:
        largest = ImageChops.lighter(largest, band)
    hist = largest.histogram()
    outliers = sum(hist[OUTLIER_DELTA + 1:]) / (a.size[0] * a.size[1])
    return mad, outliers


def compare(body_left: bytes, body_right: bytes):
    """Yield (path, detail, left, right) for every image difference."""
    decoded = []
    for side, data in (("left", body_left), ("right", body_right)):
        try:
            decoded.append(_decode(data))
        except Exception as exc:  # Pillow raises several unrelated types for broken input
            decoded.append(None)
            yield "$image", f"undecodable on {side} ({exc.__class__.__name__})", len(body_left), len(body_right)
    if None in decoded:
        return
    (fl, nl, il), (fr, nr, ir) = decoded
    if fl != fr:
        yield "$image.format", "value", fl, fr
    if nl != nr:
        yield "$image.frames", "value", nl, nr
    if il.size != ir.size:
        yield "$image.size", "value", f"{il.size[0]}x{il.size[1]}", f"{ir.size[0]}x{ir.size[1]}"
        return
    mad, outliers = pixel_stats(il, ir)
    if mad > MAD_THRESHOLD or outliers > OUTLIER_SHARE:
        yield ("$image.pixels", f"mean abs diff {mad:.2f} (max {MAD_THRESHOLD}), pixels off by >{OUTLIER_DELTA}: "
               f"{outliers:.2%} (max {OUTLIER_SHARE:.0%})", round(mad, 2), round(outliers, 4))


# --- fixtures ----------------------------------------------------------------

def _scene(w, h, mode="RGB"):
    """Deterministic test picture: smooth gradients (encoder noise) plus hard edges and a fine
    grid (resampler differences) and an asymmetric marker (orientation and crop anchor)."""
    from PIL import Image, ImageDraw

    r = Image.linear_gradient("L").resize((w, h))
    g = Image.linear_gradient("L").rotate(90).resize((w, h))
    b = Image.radial_gradient("L").resize((w, h))
    im = Image.merge("RGB", (r, g, b))
    draw = ImageDraw.Draw(im)
    for i in range(0, w, max(8, w // 40)):
        draw.line([(i, int(h * 0.8)), (i, h)], fill=(240, 240, 240), width=1)
    draw.rectangle([w // 10, h // 10, w // 3, h // 3], fill=(247, 147, 26))
    draw.ellipse([w // 2, h // 4, w // 2 + w // 4, h // 4 + h // 4], fill=(20, 20, 160), outline=(255, 255, 255), width=4)
    draw.polygon([(int(w * 0.75), int(h * 0.6)), (int(w * 0.95), int(h * 0.9)), (int(w * 0.6), int(h * 0.9))], fill=(10, 140, 60))
    if mode == "RGBA":
        alpha = Image.radial_gradient("L").resize((w, h)).point(lambda v: 255 - v)
        im = im.convert("RGBA")
        im.putalpha(alpha)
    return im


def write_fixtures(directory):
    """Write the source pictures into `directory`; returns their file names.

    landscape.png  larger than the target, wider than tall: downscale + centre crop
    small.jpg      smaller than the target: Glide's crop fit upscales
    alpha.png      transparency through to WebP
    rotated.jpg    stored 1200x800 with EXIF Orientation 6: must come out rotated
    photo.webp     WebP source re-encoded to WebP
    """
    from PIL import Image

    os.makedirs(directory, mode=0o755, exist_ok=False)
    _scene(1600, 1000).save(os.path.join(directory, "landscape.png"), "PNG")
    _scene(480, 320).save(os.path.join(directory, "small.jpg"), "JPEG", quality=92)
    _scene(1000, 1000, "RGBA").save(os.path.join(directory, "alpha.png"), "PNG")
    exif = Image.Exif()
    exif[0x0112] = 6
    _scene(1200, 800).save(os.path.join(directory, "rotated.jpg"), "JPEG", quality=92, exif=exif.tobytes())
    _scene(1200, 900).save(os.path.join(directory, "photo.webp"), "WEBP", quality=90)
    return list(FIXTURE_NAMES)


def fixture_dirs(storage_app, stamp):
    """(source dir, OLD's Glide cache dir for it). Both under OLD's storage/app, both gitignored there."""
    name = FIXTURE_PREFIX + stamp
    return os.path.join(storage_app, name), os.path.join(storage_app, "private", ".cache", name)


def remove_fixtures(storage_app, stamp):
    for path in fixture_dirs(storage_app, stamp):
        shutil.rmtree(path, ignore_errors=True)


def stale_fixture_stamps(storage_app, now, max_age=dt.timedelta(hours=24)):
    """Stamps of fixture dirs a killed run left behind (same 24 h rule as stale clones); others are left alone."""
    stamps = set()
    for parent in (storage_app, os.path.join(storage_app, "private", ".cache")):
        if os.path.isdir(parent):
            stamps |= {n[len(FIXTURE_PREFIX):] for n in os.listdir(parent) if n.startswith(FIXTURE_PREFIX)}
    stale = []
    for stamp in sorted(stamps):
        try:
            created = dt.datetime.strptime(stamp, "%Y%m%dT%H%M%SZ").replace(tzinfo=dt.timezone.utc)
        except ValueError:
            continue
        if now - created > max_age:
            stale.append(stamp)
    return stale
