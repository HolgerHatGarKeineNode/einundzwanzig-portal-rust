"""Response diff engine for the parity harness (test-strategy section 1.4).

A capture is a dict: {"status": int, "headers": [[name, value], ...],
"body": bytes, "t0": float, "t1": float, "request_host": str} with t0/t1 the
client-side wall clock (epoch seconds) right before sending and right after
reading the response, and request_host the Host header that was sent.

Rules:
- JSON is compared after parsing, with strict types: "12.5" != 12.5, 1 != 1.0,
  true != 1, [] != {}. Object key order is ignored, array order is strict.
- An array whose length differs is ONE difference at the array path (with the
  first diverging index as detail), not one per shifted element.
- Headers are strict by default; only the transport-noise set is dropped, plus
  three one-sided framework headers, each only in its documented shape
  (_one_sided_framework_header). Left is OLD, right is NEW.
- text/calendar on both sides is compared at event level (lib/ics.py: VEVENTs
  by UID, calendar properties, VTIMEZONE transitions); raster images on both
  sides by format, frames, pixel size and a pixel tolerance (lib/images.py).
- A request marked body="html-redesign" skips the body when OLD answered
  text/html (a redesigned page, compared by page-level checks), with an info
  entry; status and headers stay strict.
- Normalizations each carry a reason (see NORMALIZATIONS); nothing is sorted.
"""

from __future__ import annotations

import datetime as dt
import json
import re

from . import ics, images

DROPPED_HEADERS = {"date", "server", "x-powered-by", "content-length", "connection"}
SESSION_VALUE_HEADERS = {"mcp-session-id"}
THROTTLE_ONLY_HEADERS = {"x-ratelimit-remaining"}

# Request-time timestamps that only exist on writes; replaced by "<now>" only if
# the value lies inside [t0 - 1 s, t1 + 1 s] of the side that produced it.
NOW_FIELDS = {"created_at", "updated_at", "occurred_at", "approved_at", "last_used_at"}
NOW_BOUNDARY_KEYS = {"next_event", "future_events_count"}
NOW_BOUNDARY_WINDOW_S = 60.0

NORMALIZATIONS = {
    "dropped-headers": "Date, Server, X-Powered-By, Content-Length, Connection: transport noise",
    "set-cookie": "cookie value -> <session>, Expires -> <date>, Max-Age -> <n>: random per run / wall clock; name and "
                  "other attributes strict (path \"\"); the Max-Age values are compared on their own per cookie name "
                  "within COOKIE_MAX_AGE_TOLERANCE_S (path \"max-age\"), so accepting a cookie's form never accepts "
                  "another lifetime",
    "mcp-session-id": "value -> <session>: random per run; presence strict",
    "x-ratelimit-remaining": "compared only in throttle scenarios: depends on pacing",
    "now-fields": "write scenarios only: created_at/updated_at/*_iso/... -> <now> inside [t0-1s, t1+1s]",
    "cookie-max-age": "Set-Cookie Max-Age = Expires - now: compared with +-2 s tolerance",
    "random-by-design": "text bodies: values OLD randomizes on purpose (see RANDOM_BY_DESIGN), replaced only if they match the documented shape",
    "old-host-echo": "Host response header present only on OLD and equal to the request Host: `php artisan serve` (PHP built-in server) echoes the request Host; dropped only when NEW sends no Host and OLD sends exactly the request Host once",
    "new-cors-vary": "Vary: access-control-request-method, access-control-request-headers present only on NEW: added by the framework CORS layer to every response; dropped only when OLD sends no Vary and NEW sends exactly this one value",
    "new-request-id": "X-Request-Id present only on NEW: laravel-rust logging.md \"Every response includes its request ID in the `X-Request-Id` header\"; dropped only when OLD sends none and NEW sends exactly one generated ID of 32 lowercase hex digits",
    "html-redesign-body": "body not compared when the corpus request is marked body=html-redesign AND OLD answered text/html: an HTML page is a redesign (plan: HTML differences are not objected to) and is compared by page-level checks; status and headers stay strict",
    **ics.NORMALIZATIONS,
    **images.NORMALIZATIONS,
}

BODY_MODES = ("compare", "html-redesign")

# (pattern, replacement, source). Applied to non-JSON text bodies on both sides.
RANDOM_BY_DESIGN = [
    (re.compile(r"img/vin_diesel/vin_diesel[1-9]\.webp"), "img/vin_diesel/vin_diesel<rand 1-9>.webp",
     "einundzwanzig-portal resources/views/layouts/error.blade.php: asset('img/vin_diesel/vin_diesel' . rand(1, 9) . '.webp')"),
]
COOKIE_MAX_AGE_TOLERANCE_S = 2

# The literal value NEW's framework CORS layer (tower-http CorsLayer, allow-origin *) sends.
CORS_VARY = "access-control-request-method, access-control-request-headers"
# laravel-rust-http 0.1.3 src/http/request_id.rs: "Otherwise, the request gets a new ID of 32 hex
# digits" (hex::encode, lowercase). The harness never sends X-Request-Id, so NEW always generates one.
GENERATED_REQUEST_ID = re.compile(r"[0-9a-f]{32}")

DECIMAL_STRING = re.compile(r"^-?\d+\.\d+$")


def header_map(headers):
    out: dict[str, list[str]] = {}
    for name, value in headers:
        out.setdefault(name.lower(), []).append(value)
    return out


def content_type(capture) -> str:
    values = header_map(capture["headers"]).get("content-type", [""])
    return values[0].lower()


def json_type(value) -> str:
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "bool"
    if isinstance(value, int):
        return "int"
    if isinstance(value, float):
        return "float"
    if isinstance(value, str):
        return "string"
    if isinstance(value, list):
        return "array"
    return "object"


def _key_path(path: str, key: str) -> str:
    if re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", key):
        return f"{path}.{key}"
    return f"{path}[{json.dumps(key, ensure_ascii=False)}]"


def _short(value, limit=120):
    text = json.dumps(value, ensure_ascii=False) if not isinstance(value, str) else json.dumps(value, ensure_ascii=False)
    return text if len(text) <= limit else text[: limit - 3] + "..."


def json_diff(a, b, path="$"):
    """Yield (path, detail, left, right) for every strict difference."""
    ta, tb = json_type(a), json_type(b)
    if ta != tb:
        yield path, f"type {ta} != {tb}", a, b
        return
    if ta == "object":
        for key in sorted(set(a) | set(b)):
            sub = _key_path(path, key)
            if key not in b:
                yield sub, "missing on right", a[key], None
            elif key not in a:
                yield sub, "missing on left", None, b[key]
            else:
                yield from json_diff(a[key], b[key], sub)
    elif ta == "array":
        if len(a) != len(b):
            first = next((i for i in range(min(len(a), len(b))) if not strict_equal(a[i], b[i])), min(len(a), len(b)))
            yield path, f"array length {len(a)} != {len(b)}, first divergence at index {first}", len(a), len(b)
            return
        for i, (x, y) in enumerate(zip(a, b)):
            yield from json_diff(x, y, f"{path}[{i}]")
    elif a != b:
        yield path, "value", a, b


def strict_equal(a, b) -> bool:
    return next(json_diff(a, b), None) is None


def _parse_iso(value):
    if not isinstance(value, str) or len(value) < 10:
        return None
    try:
        parsed = dt.datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        return None
    if parsed.tzinfo is None:
        parsed = parsed.replace(tzinfo=dt.timezone.utc)
    return parsed.timestamp()


def normalize_now_fields(value, t0, t1):
    """Write scenarios: replace request-time timestamps inside the side's own window."""
    if isinstance(value, dict):
        out = {}
        for key, item in value.items():
            is_now_key = key in NOW_FIELDS or key.endswith("_iso")
            ts = _parse_iso(item) if is_now_key else None
            if ts is not None and t0 - 1.0 <= ts <= t1 + 1.0:
                out[key] = "<now>"
            else:
                out[key] = normalize_now_fields(item, t0, t1)
        return out
    if isinstance(value, list):
        return [normalize_now_fields(item, t0, t1) for item in value]
    return value


def _timestamps_in(value):
    if isinstance(value, dict):
        for item in value.values():
            yield from _timestamps_in(item)
    elif isinstance(value, list):
        for item in value:
            yield from _timestamps_in(item)
    else:
        ts = _parse_iso(value)
        if ts is not None:
            yield ts


def _now_boundary(path, left, right, t0) -> bool:
    if not any(re.search(rf"\.{k}\b", path) for k in NOW_BOUNDARY_KEYS):
        return False
    return any(abs(ts - t0) <= NOW_BOUNDARY_WINDOW_S for side in (left, right) for ts in _timestamps_in(side))


def _cookie_shape(raw: str):
    """(shape, max_age): value and Expires normalized, Max-Age split out for a tolerance check."""
    parts = [p.strip() for p in raw.split(";")]
    name = parts[0].split("=", 1)[0]
    attrs, max_age = [], None
    for attr in parts[1:]:
        key, _, value = attr.partition("=")
        key = key.strip().lower()
        if key == "expires":
            attrs.append("expires=<date>")
        elif key == "max-age" and value.strip().lstrip("-").isdigit():
            attrs.append("max-age=<n>")
            max_age = int(value)
        else:
            attrs.append(attr.lower())
    return f"{name}=<session>; " + "; ".join(attrs), max_age


def _max_ages(raw_values):
    """{cookie name: Max-Age seconds or None} for the Set-Cookie values of one side."""
    out = {}
    for raw in raw_values:
        out[raw.split(";", 1)[0].split("=", 1)[0].strip()] = _cookie_shape(raw)[1]
    return out


def _max_ages_equal(left, right) -> bool:
    if set(left) != set(right):
        return True  # a missing or extra cookie already differs in the shape list
    for name, age_l in left.items():
        age_r = right[name]
        if (age_l is None) != (age_r is None):
            return False
        if age_l is not None and abs(age_l - age_r) > COOKIE_MAX_AGE_TOLERANCE_S:
            return False
    return True


def _one_sided_framework_header(name, vl, vr, left) -> bool:
    """True only for the three documented one-sided headers in their exact shape (see NORMALIZATIONS)."""
    if name == "host":
        host = left.get("request_host")
        return vr is None and host is not None and vl == [host]
    if name == "vary":
        return vl is None and vr == [CORS_VARY]
    if name == "x-request-id":
        return vl is None and vr is not None and len(vr) == 1 and GENERATED_REQUEST_ID.fullmatch(vr[0]) is not None
    return False


def compare_headers(left, right, scenario):
    hl, hr = header_map(left["headers"]), header_map(right["headers"])
    for name in sorted(set(hl) | set(hr)):
        if name in DROPPED_HEADERS:
            continue
        if _one_sided_framework_header(name, hl.get(name), hr.get(name), left):
            continue
        if name in THROTTLE_ONLY_HEADERS and scenario != "throttle":
            continue
        vl, vr = hl.get(name), hr.get(name)
        if name == "set-cookie":
            shapes_l = [_cookie_shape(v)[0] for v in vl or []]
            shapes_r = [_cookie_shape(v)[0] for v in vr or []]
            if shapes_l != shapes_r:
                yield f"header:{name}", "", "", shapes_l, shapes_r
            ages_l, ages_r = _max_ages(vl or []), _max_ages(vr or [])
            if not _max_ages_equal(ages_l, ages_r):
                yield (f"header:{name}", "max-age", "Max-Age per cookie", [f"{n}={a}" for n, a in sorted(ages_l.items())],
                       [f"{n}={a}" for n, a in sorted(ages_r.items())])
            continue
        if name in SESSION_VALUE_HEADERS:
            vl = ["<session>"] * len(vl) if vl else vl
            vr = ["<session>"] * len(vr) if vr else vr
        if vl != vr:
            yield f"header:{name}", "", "", vl, vr


def apply_random_by_design(text: str) -> str:
    for pattern, replacement, _source in RANDOM_BY_DESIGN:
        text = pattern.sub(replacement, text)
    return text


def compare_bodies(left, right, scenario):
    ct_l, ct_r = content_type(left), content_type(right)
    bl, br = left["body"], right["body"]
    if "json" in ct_l and "json" in ct_r:
        try:
            jl = json.loads(bl) if bl else None
            jr = json.loads(br) if br else None
        except (ValueError, UnicodeDecodeError) as exc:
            if bl != br:
                yield "body", f"unparseable JSON ({exc.__class__.__name__})", None, None, False
            return
        if scenario == "write":
            jl = normalize_now_fields(jl, left["t0"], left["t1"])
            jr = normalize_now_fields(jr, right["t0"], right["t1"])
        for path, detail, a, b in json_diff(jl, jr):
            yield "body", path + " :: " + detail, a, b, _now_boundary(path, a, b, left["t0"])
        return
    if "text/calendar" in ct_l and "text/calendar" in ct_r:
        windows = ((left["t0"], left["t1"]), (right["t0"], right["t1"]))
        for path, detail, a, b in ics.compare(bl.decode("utf-8", "replace"), br.decode("utf-8", "replace"), windows):
            yield "body", path + " :: " + detail, a, b, "now-crossing" if detail == "crossed now" else False
        return
    if images.is_raster(ct_l) and images.is_raster(ct_r):
        for path, detail, a, b in images.compare(bl, br):
            yield "body", path + " :: " + detail, a, b, False
        return
    if bl == br:
        return
    tl, tr = bl.decode("utf-8", "replace"), br.decode("utf-8", "replace")
    if apply_random_by_design(tl) != apply_random_by_design(tr):
        at = next((i for i, (x, y) in enumerate(zip(tl, tr)) if x != y), min(len(tl), len(tr)))
        yield "body", f"text differs at offset {at}", tl[max(0, at - 60):at + 60], tr[max(0, at - 60):at + 60], False


def compare(left, right, scenario="read", body="compare"):
    """Return (differences, infos). Each difference is a dict with where/path/detail/left/right/flag.

    body: "compare" (default) or "html-redesign" (body skipped when OLD answered text/html)."""
    if body not in BODY_MODES:
        raise ValueError(f"unknown body mode {body!r}")
    diffs, infos = [], []
    if left["status"] != right["status"]:
        diffs.append({"where": "status", "path": "", "detail": "status", "left": left["status"], "right": right["status"], "flag": None})
    for where, path, detail, a, b in compare_headers(left, right, scenario):
        diffs.append({"where": where, "path": path, "detail": detail, "left": a, "right": b, "flag": None})
    if body == "html-redesign" and content_type(left).startswith("text/html"):
        infos.append({"where": "body", "detail": "not compared: OLD answered text/html (html-redesign)"})
        return diffs, infos
    body_diffs = list(compare_bodies(left, right, scenario))
    for where, detail, a, b, boundary in body_diffs:
        path, _, rest = detail.partition(" :: ")
        if boundary == "now-crossing":  # ics.crossed_now: expected of any correct implementation
            infos.append({"where": where, "path": path, "detail": "ics-now-crossing: event crossed now between the "
                                                                  "requests", "left": _short(a), "right": _short(b)})
            continue
        diffs.append({
            "where": where,
            "path": path if rest else "",
            "detail": rest or detail,
            "left": _short(a),
            "right": _short(b),
            "flag": "now-boundary" if boundary else None,
        })
    if not body_diffs and left["body"] != right["body"]:
        infos.append({"where": "body", "detail": "semantically equal after parsing/normalization, bytes differ"})
    return diffs, infos
