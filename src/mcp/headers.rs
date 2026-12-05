//! laravel/mcp 1.2.1's `ValidateMcpHeaders` and `ValidateOrigin`: the transport headers a request
//! must carry before it reaches authentication. A legacy request may name only a version
//! `initialize` agrees to; a modern one must mirror its protocol version, method and name in the
//! `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` headers.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};

use super::protocol::{PROTOCOL_VERSION_META, is_legacy, meta, name_key};

const PROTOCOL_VERSION: &str = "MCP-Protocol-Version";
const METHOD: &str = "Mcp-Method";
const NAME: &str = "Mcp-Name";

const BASE64_PREFIX: &[u8] = b"=?base64?";
const BASE64_SUFFIX: &[u8] = b"?=";

/// `ValidateMcpHeaders::handle`: the JSON body of the `400` that refuses the request, if any.
/// `header` gives the first value of a request header as sent.
pub fn refusal<'a>(body: &[u8], header: impl Fn(&str) -> Option<&'a [u8]>) -> Option<String> {
    let Ok(Value::Object(body)) = serde_json::from_slice::<Value>(body) else {
        return None;
    };
    let id = body.get("id").filter(|id| !id.is_null())?;
    let method = body.get("method")?.as_str()?;
    let empty = Map::new();
    let params = match body.get("params") {
        Some(Value::Object(params)) => params,
        _ => &empty,
    };

    if is_legacy(params) {
        return unsupported_legacy_version(header(PROTOCOL_VERSION)).map(|error| respond(id, error));
    }

    let version = meta(params).and_then(|meta| meta.get(PROTOCOL_VERSION_META));
    let name_key = name_key(method);
    let name = name_key.and_then(|key| params.get(key));
    let mismatch = mismatch(PROTOCOL_VERSION, header(PROTOCOL_VERSION), version, true)
        .or_else(|| mismatch(METHOD, header(METHOD), body.get("method"), true))
        .or_else(|| mismatch(NAME, header(NAME), name, name_key.is_some()))?;

    Some(respond(id, json!({ "code": -32020, "message": mismatch })))
}

/// `unsupportedLegacyVersion`: a version header outside `initializeSupported()`.
fn unsupported_legacy_version(version: Option<&[u8]>) -> Option<Value> {
    let version = version.filter(|version| !version.is_empty())?;
    if super::INITIALIZE_VERSIONS
        .iter()
        .any(|supported| supported.as_bytes() == version)
    {
        return None;
    }
    if super::SERVER_PROTOCOL_VERSIONS
        .iter()
        .any(|supported| supported.as_bytes() == version)
    {
        return Some(json!({
            "code": -32602,
            "message": format!(
                "Invalid params: The request [_meta] is missing the required [{PROTOCOL_VERSION_META}] member."
            ),
        }));
    }

    Some(json!({
        "code": -32022,
        "message": "Unsupported protocol version",
        "data": { "supported": super::INITIALIZE_VERSIONS, "requested": printable(version) },
    }))
}

/// `mismatch`: the header is required, carries only safe characters and equals the body's value.
fn mismatch(header: &str, value: Option<&[u8]>, expected: Option<&Value>, required: bool) -> Option<String> {
    let value = value.map(trim_space_tab).filter(|value| !value.is_empty());
    let Some(value) = value else {
        return required.then(|| format!("Header mismatch: The [{header}] header is required."));
    };
    if !is_header_safe(value) {
        return Some(format!(
            "Header mismatch: The [{header}] header value contains invalid characters."
        ));
    }
    let value = if header == NAME {
        from_header(value)
    } else {
        value.to_vec()
    };
    let expected = expected?.as_str()?;
    if value == expected.as_bytes() {
        return None;
    }

    Some(format!(
        "Header mismatch: The [{header}] header value [{}] does not match the request body value [{expected}].",
        printable(&value)
    ))
}

/// Visible ASCII, space and tab only.
fn is_header_safe(value: &[u8]) -> bool {
    value.iter().all(|byte| matches!(byte, 0x20..=0x7E | b'\t'))
}

/// `trim($value, " \t")`.
fn trim_space_tab(value: &[u8]) -> &[u8] {
    let start = value
        .iter()
        .position(|byte| !matches!(byte, b' ' | b'\t'))
        .unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|byte| !matches!(byte, b' ' | b'\t'))
        .map_or(start, |end| end + 1);

    &value[start..end]
}

/// `HeaderValue::fromHeader`: a `=?base64?…?=` value is decoded when it is strict base64.
fn from_header(header: &[u8]) -> Vec<u8> {
    if !is_base64(header) {
        return header.to_vec();
    }
    let encoded = &header[BASE64_PREFIX.len()..header.len() - BASE64_SUFFIX.len()];

    STANDARD.decode(encoded).unwrap_or_else(|_| header.to_vec())
}

fn is_base64(value: &[u8]) -> bool {
    value.len() >= BASE64_PREFIX.len() + BASE64_SUFFIX.len()
        && value.starts_with(BASE64_PREFIX)
        && value.ends_with(BASE64_SUFFIX)
}

/// `printable`: the value when it is UTF-8 without control characters, else `HeaderValue`'s
/// string form, which wraps anything that is not plain visible ASCII in `=?base64?…?=`.
fn printable(value: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(value)
        && !text.chars().any(char::is_control)
    {
        return text.to_owned();
    }
    let visible = |byte: &u8| matches!(byte, 0x21..=0x7E);
    let plain = !is_base64(value)
        && value.first().is_some_and(visible)
        && value.last().is_some_and(visible)
        && is_header_safe(value);
    if plain {
        return String::from_utf8_lossy(value).into_owned();
    }

    format!("=?base64?{}?=", STANDARD.encode(value))
}

/// `response()->json([...], 400)`: the body's own `id`, whatever its type.
fn respond(id: &Value, error: Value) -> String {
    crate::php::json::encode_escaped(&json!({ "jsonrpc": "2.0", "id": id, "error": error }))
}

/// `ValidateOrigin::allowed`: no `Origin`, a loopback origin, or the app's own.
pub fn origin_allowed(origin: Option<&[u8]>, app_url: &str) -> bool {
    let Some(origin) = origin else {
        return true;
    };
    let Some((origin, host)) = std::str::from_utf8(origin).ok().and_then(normalize) else {
        return false;
    };
    if matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") {
        return true;
    }

    normalize(app_url).is_some_and(|(allowed, _)| allowed == origin)
}

/// `ValidateOrigin::normalize`: `scheme://host[:port]` of an http(s) origin without the default
/// port, and its host. `parse_url` refuses a port that is not a number up to 65535.
fn normalize(origin: &str) -> Option<(String, String)> {
    let origin = crate::php::trim(origin).to_ascii_lowercase();
    let (scheme, rest) = origin.split_once("://")?;
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let (host, port) = match authority.find(']') {
        Some(bracket) if authority.starts_with('[') => {
            let port = &authority[bracket + 1..];
            (&authority[..=bracket], port.strip_prefix(':').unwrap_or(port))
        }
        _ => authority.split_once(':').unwrap_or((authority, "")),
    };
    if host.is_empty() {
        return None;
    }
    let port = match port {
        "" => None,
        digits if digits.bytes().all(|byte| byte.is_ascii_digit()) => Some(digits.parse::<u16>().ok()?),
        _ => return None,
    };
    let default = if scheme == "https" { 443 } else { 80 };

    let normalized = match port.filter(|port| *port != default) {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    };

    Some((normalized, host.to_owned()))
}

/// `ValidateOrigin`'s refusal.
pub fn forbidden_origin() -> String {
    crate::php::json::encode_escaped(&json!({
        "jsonrpc": "2.0",
        "error": { "code": -32600, "message": "Forbidden: The request origin is not allowed." },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(body: Value, headers: &[(&str, &str)]) -> Option<Value> {
        let body = body.to_string();
        let lookup = |name: &str| {
            headers
                .iter()
                .find(|(header, _)| header.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.as_bytes())
        };

        refusal(body.as_bytes(), lookup).map(|json| serde_json::from_str(&json).unwrap())
    }

    #[test]
    fn origins_are_loopback_or_the_app_itself() {
        let app = "http://portal.test";
        assert!(origin_allowed(None, app));
        assert!(origin_allowed(Some(b"http://localhost:6274"), app));
        assert!(origin_allowed(Some(b"https://[::1]"), app));
        assert!(origin_allowed(Some(b" HTTP://Portal.test:80 "), app));
        assert!(!origin_allowed(Some(b"http://portal.test:8080"), app));
        assert!(!origin_allowed(Some(b"https://parity-foreign.invalid"), app));
        assert!(!origin_allowed(Some(b""), app));
        assert!(!origin_allowed(Some(b"null"), app));
        assert!(!origin_allowed(Some(b"ftp://localhost"), app));
        // A fragment or userinfo marker never moves the host: parse_url reads `evil.com` here.
        assert!(!origin_allowed(Some(b"http://evil.com#@localhost"), app));
        assert!(!origin_allowed(Some(b"http://localhost.evil.com"), app));
    }

    #[test]
    fn a_legacy_request_names_only_a_version_initialize_agrees_to() {
        let ping = json!({"jsonrpc": "2.0", "id": 7, "method": "ping"});
        assert_eq!(refused(ping.clone(), &[]), None);
        assert_eq!(refused(ping.clone(), &[("MCP-Protocol-Version", "2025-06-18")]), None);
        assert_eq!(
            refused(ping.clone(), &[("MCP-Protocol-Version", "2024-11-05")]).unwrap()["error"],
            json!({
                "code": -32022,
                "message": "Unsupported protocol version",
                "data": {"supported": crate::mcp::INITIALIZE_VERSIONS, "requested": "2024-11-05"},
            })
        );
        assert_eq!(
            refused(ping, &[("MCP-Protocol-Version", "2026-07-28")]).unwrap()["error"]["code"],
            -32602
        );
        // A notification has no id and is never refused here.
        let notification = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert_eq!(refused(notification, &[("MCP-Protocol-Version", "1999-01-01")]), None);
    }

    #[test]
    fn a_modern_request_mirrors_its_version_method_and_name() {
        let call = json!({
            "jsonrpc": "2.0",
            "id": "a",
            "method": "tools/call",
            "params": {
                "name": "list-countries-tool",
                "_meta": {
                    "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                    "io.modelcontextprotocol/clientCapabilities": {},
                },
            },
        });
        let mirrored = [
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/call"),
            ("Mcp-Name", " list-countries-tool\t"),
        ];
        assert_eq!(refused(call.clone(), &mirrored), None);

        let encoded = format!("=?base64?{}?=", STANDARD.encode("list-countries-tool"));
        let base64 = [mirrored[0], mirrored[1], ("Mcp-Name", encoded.as_str())];
        assert_eq!(refused(call.clone(), &base64), None);

        let missing_version = refused(call.clone(), &mirrored[1..]).unwrap();
        assert_eq!(missing_version["id"], "a");
        assert_eq!(
            missing_version["error"],
            json!({"code": -32020, "message": "Header mismatch: The [MCP-Protocol-Version] header is required."})
        );
        let wrong_method = [mirrored[0], ("Mcp-Method", "tools/list"), mirrored[2]];
        assert_eq!(
            refused(call.clone(), &wrong_method).unwrap()["error"]["message"],
            "Header mismatch: The [Mcp-Method] header value [tools/list] does not match the request body value [tools/call]."
        );
        assert_eq!(
            refused(call, &mirrored[..2]).unwrap()["error"]["message"],
            "Header mismatch: The [Mcp-Name] header is required."
        );
    }
}
