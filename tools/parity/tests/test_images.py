"""Unit tests for the raster image comparison and the image fixtures (lib/images.py)."""

import io
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from PIL import Image, ImageDraw, ImageOps  # noqa: E402

from lib import diff, images  # noqa: E402

SIDE = 900


def encode(im, fmt="WEBP", **kw):
    out = io.BytesIO()
    im.save(out, fmt, **kw)
    return out.getvalue()


def cap(body, ctype="image/webp", status=200):
    return {"status": status, "headers": [["Content-Type", ctype], ["Cache-Control", "public, max-age=31536000"]],
            "body": body, "t0": 1.0, "t1": 1.1, "request_host": "portal.test"}


def found(left, right, ctype="image/webp", ctype_right=None):
    return [(d["path"], d["detail"]) for d in diff.compare(cap(left, ctype), cap(right, ctype_right or ctype))[0]]


def glide_like(source, anchor="center", resample=Image.LANCZOS):
    """fit=crop: cover-resize, then crop SIDE x SIDE at the anchor (Glide's default anchor is the centre)."""
    im = ImageOps.exif_transpose(source)
    scale = max(SIDE / im.size[0], SIDE / im.size[1])
    im = im.resize((round(im.size[0] * scale), round(im.size[1] * scale)), resample)
    if anchor == "center":
        left, top = (im.size[0] - SIDE) // 2, (im.size[1] - SIDE) // 2
    else:
        left, top = 0, 0
    return im.crop((left, top, left + SIDE, top + SIDE))


class Fixtures(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.dir = os.path.join(cls.tmp.name, "parity-fixtures-20261202T000000Z")
        cls.names = images.write_fixtures(cls.dir)

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def open(self, name):
        im = Image.open(os.path.join(self.dir, name))
        self.addCleanup(im.close)
        return im

    def test_five_decodable_sources_in_the_formats_named(self):
        self.assertEqual(self.names, list(images.FIXTURE_NAMES))
        self.assertEqual([self.open(n).format for n in self.names], ["PNG", "JPEG", "PNG", "JPEG", "WEBP"])

    def test_rotated_fixture_carries_exif_orientation_six(self):
        im = self.open("rotated.jpg")
        self.assertEqual(im.getexif().get(0x0112), 6)
        self.assertEqual(im.size, (1200, 800))
        self.assertEqual(ImageOps.exif_transpose(im).size, (800, 1200))

    def test_alpha_fixture_has_transparency(self):
        self.assertEqual(self.open("alpha.png").getextrema()[3][0], 0)

    def test_remove_and_stale_rules(self):
        import datetime as dt
        root = os.path.join(self.tmp.name, "storage-app")
        for stamp in ("20261130T000000Z", "20261202T000000Z"):
            src, cache = images.fixture_dirs(root, stamp)
            os.makedirs(src)
            os.makedirs(cache)
        os.makedirs(os.path.join(root, images.FIXTURE_PREFIX + "not-a-stamp"))
        now = dt.datetime(2026, 12, 2, 12, tzinfo=dt.timezone.utc)
        self.assertEqual(images.stale_fixture_stamps(root, now), ["20261130T000000Z"])
        images.remove_fixtures(root, "20261130T000000Z")
        self.assertEqual(sorted(os.listdir(root)), sorted([images.FIXTURE_PREFIX + "20261202T000000Z",
                                                           images.FIXTURE_PREFIX + "not-a-stamp", "private"]))
        self.assertEqual(os.listdir(os.path.join(root, "private", ".cache")), [images.FIXTURE_PREFIX + "20261202T000000Z"])


class Comparison(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.source = images._scene(1600, 1000)
        cls.picture = glide_like(cls.source)
        cls.reference = encode(cls.picture, quality=90)

    def test_identical_bytes_pass(self):
        self.assertEqual(found(self.reference, self.reference), [])

    def test_other_encoder_and_resampler_stay_under_the_threshold(self):
        """Stand-in for a correct NEW: bicubic resize + lossless WebP against Lanczos + lossy WebP q90."""
        other = encode(glide_like(self.source, resample=Image.BICUBIC), lossless=True)
        self.assertNotEqual(other, self.reference)
        self.assertEqual(found(self.reference, other), [])
        mad, outliers = images.pixel_stats(images._decode(self.reference)[2], images._decode(other)[2])
        self.assertLess(mad, images.MAD_THRESHOLD / 2)
        self.assertLess(outliers, images.OUTLIER_SHARE / 2)

    def test_other_size_is_one_difference(self):
        smaller = encode(self.picture.resize((450, 450)), quality=90)
        self.assertEqual(found(self.reference, smaller), [("$image.size", "value")])

    def test_wrong_crop_anchor_is_a_pixel_difference(self):
        top_left = encode(glide_like(self.source, anchor="top-left"), quality=90)
        self.assertEqual([p for p, _ in found(self.reference, top_left)], ["$image.pixels"])

    def test_stretch_instead_of_crop_is_a_pixel_difference(self):
        stretched = encode(self.source.resize((SIDE, SIDE), Image.LANCZOS), quality=90)
        self.assertEqual([p for p, _ in found(self.reference, stretched)], ["$image.pixels"])

    def test_global_colour_shift_is_caught_by_the_mean_rule_alone(self):
        """A wrong colour transform (e.g. gamma or colour profile) moves every pixel a little: no outliers."""
        shifted = self.picture.point(lambda v: min(255, v + 12))
        mad, outliers = images.pixel_stats(images._decode(self.reference)[2],
                                           images._decode(encode(shifted, quality=90))[2])
        self.assertGreater(mad, images.MAD_THRESHOLD)
        self.assertLess(mad, 4 * images.MAD_THRESHOLD)
        self.assertEqual(outliers, 0)
        self.assertEqual([p for p, _ in found(self.reference, encode(shifted, quality=90))], ["$image.pixels"])

    def test_small_local_defect_is_caught_by_the_outlier_rule_alone(self):
        damaged = self.picture.copy()
        ImageDraw.Draw(damaged).rectangle([0, 0, 109, 109], fill=(0, 0, 0))  # 1.5 % of the pixels
        mad, outliers = images.pixel_stats(images._decode(self.reference)[2],
                                           images._decode(encode(damaged, quality=90))[2])
        self.assertLess(mad, images.MAD_THRESHOLD)
        self.assertGreater(outliers, images.OUTLIER_SHARE)
        self.assertEqual([p for p, _ in found(self.reference, encode(damaged, quality=90))], ["$image.pixels"])

    def test_format_mismatch_is_reported_even_with_equal_pixels(self):
        png = encode(self.picture, "PNG")
        self.assertEqual(found(self.reference, png), [("$image.format", "value")])

    def test_undecodable_side_is_one_difference(self):
        self.assertEqual([p for p, _ in found(self.reference, b"not an image")], ["$image"])

    def test_exif_orientation_is_applied_before_comparing(self):
        upright = self.picture.crop((0, 0, 600, 900))
        exif = Image.Exif()
        exif[0x0112] = 6
        stored_sideways = encode(upright.transpose(Image.Transpose.ROTATE_90), "JPEG", quality=95, exif=exif.tobytes())
        self.assertEqual(found(encode(upright, "JPEG", quality=95), stored_sideways, "image/jpeg"), [])

    def test_invisible_pixels_do_not_count(self):
        a = Image.new("RGBA", (64, 64), (255, 0, 0, 0))
        b = Image.new("RGBA", (64, 64), (0, 0, 255, 0))
        self.assertEqual(found(encode(a, "PNG"), encode(b, "PNG"), "image/png"), [])
        b.putpixel((0, 0), (0, 0, 255, 255))
        self.assertEqual(found(encode(a, "PNG"), encode(b, "PNG"), "image/png"), [])  # one pixel of 4096: under 1 %
        opaque = Image.new("RGBA", (64, 64), (0, 0, 255, 255))
        self.assertEqual([p for p, _ in found(encode(a, "PNG"), encode(opaque, "PNG"), "image/png")], ["$image.pixels"])

    def test_svg_is_compared_as_text_not_as_raster(self):
        self.assertFalse(images.is_raster("image/svg+xml"))
        self.assertTrue(images.is_raster("image/webp"))
        self.assertEqual([p for p, _ in found(b"<svg a/>", b"<svg b/>", "image/svg+xml")], [""])

    def test_status_and_cache_headers_stay_strict(self):
        left = cap(self.reference)
        right = {**cap(self.reference), "headers": [["Content-Type", "image/webp"], ["Cache-Control", "no-cache"]]}
        self.assertEqual([d["where"] for d in diff.compare(left, right)[0]], ["header:cache-control"])


if __name__ == "__main__":
    unittest.main()
