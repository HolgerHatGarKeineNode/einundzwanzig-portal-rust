//! laravel/mcp's `OAuthRegisterController`: OAuth dynamic client registration (RFC 7591) for MCP
//! clients, which become public Passport clients of the authorization code grant.

use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::{body_input, json};
use crate::models::PassportClient;
use crate::oauth::{REGISTERED_GRANT_TYPES, SCOPES};
use crate::php::validate::{Rule, Validator, is_url_with};

/// `config('mcp.redirect_domains')` of the PHP app; it allows no custom schemes.
const REDIRECT_DOMAINS: [&str; 3] = ["https://claude.ai/", "https://claude.com/", "http://localhost/"];
/// `isLocalhostUrl`, allowed because `http://localhost` is among the redirect domains.
const LOOPBACK_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];
const METADATA_FIELDS: [&str; 5] = ["client_name", "name", "redirect_uris", "logo_uri", "client_uri"];

#[laravel::query]
pub struct RegistrationQuery {
    client_name: Option<Value>,
    name: Option<Value>,
    redirect_uris: Option<Value>,
    logo_uri: Option<Value>,
    client_uri: Option<Value>,
}

/// `POST /oauth/register`.
pub async fn store(Query(query): Query<RegistrationQuery>, request: Request) -> laravel::Result<Response> {
    let input = all_input(query, body_input(&request).await);
    let errors = validate(&input).await?;
    if let Some((_, first)) = errors.first() {
        let redirect_error = errors.iter().find(|(field, _)| field.starts_with("redirect_uris"));
        let (error, description) = match redirect_error {
            Some((_, message)) => ("invalid_redirect_uri", message),
            None => ("invalid_client_metadata", first),
        };
        return Ok(json(400, &json!({"error": error, "error_description": description})));
    }

    let redirect_uris: Vec<String> = input
        .get("redirect_uris")
        .and_then(Value::as_array)
        .map(|uris| uris.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    let name = ["client_name", "name"]
        .iter()
        .find_map(|field| input.get(*field).and_then(Value::as_str).map(str::to_owned))
        .or_else(|| {
            redirect_uris
                .first()
                .and_then(|uri| host(uri))
                .filter(|host| !host.is_empty())
        })
        .unwrap_or_else(|| "MCP Client".to_owned());
    let created = PassportClient::create()
        .id(laravel::str::uuid7())
        .name(name)
        .redirect_uris(crate::php::json::encode_escaped(&json!(redirect_uris)))
        .grant_types(crate::php::json::encode_escaped(&json!(REGISTERED_GRANT_TYPES)))
        .revoked(false)
        .await;
    let client = match created {
        Ok(client) => client,
        Err(error) => {
            tracing::error!(%error, "an MCP client could not be registered");
            return Ok(json(
                500,
                &json!({"error": "server_error", "error_description": "The client could not be registered."}),
            ));
        }
    };

    Ok(json(
        201,
        &json!({
            "client_id": client.id.to_string(),
            "grant_types": REGISTERED_GRANT_TYPES,
            "response_types": ["code"],
            "redirect_uris": client.redirect_uri_list(),
            "scope": SCOPES[0].0,
            "token_endpoint_auth_method": "none",
        }),
    ))
}

/// `$request->all()`: the body over the query string.
fn all_input(query: RegistrationQuery, body: Map<String, Value>) -> Map<String, Value> {
    let mut input = Map::new();
    let from_query = [
        query.client_name,
        query.name,
        query.redirect_uris,
        query.logo_uri,
        query.client_uri,
    ];
    for (field, value) in METADATA_FIELDS.iter().zip(from_query) {
        if let Some(value) = value {
            input.insert((*field).to_owned(), value);
        }
    }
    input.extend(body);
    input
}

/// The controller's rules, field by field in their order, each failure as (field, message).
async fn validate(input: &Map<String, Value>) -> laravel::Result<Vec<(String, String)>> {
    let mut errors = Vec::new();
    for field in ["client_name", "name"] {
        check(
            input,
            &mut errors,
            field,
            &[Rule::Nullable, Rule::String, Rule::Min(1), Rule::Max(255)],
        )
        .await?;
    }
    check(
        input,
        &mut errors,
        "redirect_uris",
        &[Rule::Required, Rule::Array, Rule::Min(1)],
    )
    .await?;
    let uris = input
        .get("redirect_uris")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for (index, uri) in uris.iter().enumerate() {
        let field = format!("redirect_uris.{index}");
        // `bail`: the closure runs only after `required` and `string` passed.
        if !check(input, &mut errors, &field, &[Rule::Required, Rule::String]).await? {
            continue;
        }
        if let Some(message) = redirect_uri_failure(&field, uri.as_str().unwrap_or_default()) {
            errors.push((field, message));
        }
    }
    for field in ["logo_uri", "client_uri"] {
        let rules = [
            Rule::Nullable,
            Rule::String,
            Rule::UrlWith(&["http", "https"]),
            Rule::Max(2048),
        ];
        check(input, &mut errors, field, &rules).await?;
    }

    Ok(errors)
}

async fn check(
    input: &Map<String, Value>,
    errors: &mut Vec<(String, String)>,
    field: &str,
    rules: &[Rule<'_>],
) -> laravel::Result<bool> {
    let mut validator = Validator::new(input);
    let passed = validator.check(field, rules).await?;
    errors.extend(validator.messages());
    Ok(passed)
}

/// The redirect URI closure: a valid `http(s)` URL on a permitted domain.
fn redirect_uri_failure(attribute: &str, uri: &str) -> Option<String> {
    let valid = match scheme(uri) {
        Some("http" | "https") => is_url_with(uri, &["http", "https"]),
        _ => false,
    };
    if !valid {
        return Some(format!("{attribute} is not a valid URL."));
    }
    let permitted = is_loopback(uri) || REDIRECT_DOMAINS.iter().any(|domain| uri.starts_with(domain));

    (!permitted).then(|| format!("{attribute} is not a permitted redirect domain."))
}

/// A plain-`http` loopback URI: the authority is exactly a loopback host with an optional numeric
/// port. The PHP app compared string prefixes, so `http://localhost:x@evil.example/cb` passed as
/// localhost while its host is `evil.example` (security fix F1).
fn is_loopback(uri: &str) -> bool {
    let Some(rest) = uri.strip_prefix("http://") else {
        return false;
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let (host, port) = match authority.strip_prefix("[::1]") {
        Some(after) => ("[::1]", after),
        None => authority.split_at(authority.find(':').unwrap_or(authority.len())),
    };
    let port_ok = match port.strip_prefix(':') {
        Some(digits) => {
            (1..=5).contains(&digits.len())
                && digits.bytes().all(|byte| byte.is_ascii_digit())
                && digits.parse::<u32>().is_ok_and(|number| number <= 65_535)
        }
        // Without a port the PHP app wanted a path: `http://localhost/`, not `http://localhost`.
        None => port.is_empty() && rest[end..].starts_with('/'),
    };

    LOOPBACK_HOSTS.contains(&host) && port_ok
}

/// `parse_url($uri, PHP_URL_SCHEME)`.
fn scheme(uri: &str) -> Option<&str> {
    let (scheme, _) = uri.split_once(':')?;
    let mut characters = scheme.chars();
    let starts = characters.next().is_some_and(|first| first.is_ascii_alphabetic());

    (starts && characters.all(|character| character.is_ascii_alphanumeric() || "+-.".contains(character)))
        .then_some(scheme)
}

/// `parse_url($uri, PHP_URL_HOST)`.
fn host(uri: &str) -> Option<String> {
    let (_, rest) = uri.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = match authority.find(']') {
        Some(bracket) if authority.starts_with('[') => &authority[..=bracket],
        _ => authority.split(':').next().unwrap_or_default(),
    };

    Some(host.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirect_uris_need_a_permitted_domain() {
        assert_eq!(
            redirect_uri_failure("redirect_uris.0", "https://claude.ai/api/mcp/auth_callback"),
            None
        );
        assert_eq!(
            redirect_uri_failure("redirect_uris.0", "http://127.0.0.1:6274/callback"),
            None
        );
        assert_eq!(
            redirect_uri_failure("redirect_uris.0", "https://claude.ai.evil.example/cb").as_deref(),
            Some("redirect_uris.0 is not a permitted redirect domain.")
        );
        assert_eq!(
            redirect_uri_failure("redirect_uris.1", "cursor://callback").as_deref(),
            Some("redirect_uris.1 is not a valid URL.")
        );
    }

    #[test]
    fn the_host_names_an_unnamed_client() {
        assert_eq!(host("https://user@claude.ai:443/cb").as_deref(), Some("claude.ai"));
        assert_eq!(host("http://[::1]:8080/cb").as_deref(), Some("[::1]"));
    }
}
