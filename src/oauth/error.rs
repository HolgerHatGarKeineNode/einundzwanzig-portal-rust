use laravel::prelude::*;

use super::build_query;

/// league/oauth2-server's `OAuthServerException` as Passport renders it: a JSON error, or a
/// redirect back to the client with the error in the query (or the fragment).
#[derive(Debug)]
pub struct OAuthError {
    error: &'static str,
    description: String,
    status: u16,
    // Boxed: the error travels in every `Result` of the grants, and most carry neither.
    hint: Option<Box<str>>,
    redirect: Option<Box<str>>,
    /// Passport's `loginRequired` and `consentRequired` put `state` before the error.
    state: Option<Option<String>>,
    /// The `WWW-Authenticate` scheme of an `invalid_client` sent with an `Authorization` header.
    challenge: Option<&'static str>,
}

impl OAuthError {
    fn new(error: &'static str, description: impl Into<String>, status: u16, hint: Option<String>) -> Self {
        Self {
            error,
            description: description.into(),
            status,
            hint: hint.map(String::into_boxed_str),
            redirect: None,
            state: None,
            challenge: None,
        }
    }

    pub fn invalid_request(parameter: &str, hint: Option<&str>) -> Self {
        Self::new(
            "invalid_request",
            "The request is missing a required parameter, includes an invalid parameter value, includes a parameter more than once, or is otherwise malformed.",
            400,
            Some(hint.map_or_else(|| format!("Check the `{parameter}` parameter"), str::to_owned)),
        )
    }

    /// `invalidClient`; `authorization` is the request's `Authorization` header.
    pub fn invalid_client(authorization: Option<&str>) -> Self {
        let mut error = Self::new("invalid_client", "Client authentication failed", 401, None);
        error.challenge = authorization.map(|header| {
            if header.starts_with("Bearer") {
                "Bearer"
            } else {
                "Basic"
            }
        });
        error
    }

    pub fn invalid_scope(scope: &str, redirect: Option<String>) -> Self {
        let hint = if scope.is_empty() {
            "Specify a scope in the request or set a default scope".to_owned()
        } else {
            format!("Check the `{}` scope", crate::php::htmlspecialchars(scope))
        };
        let mut error = Self::new(
            "invalid_scope",
            "The requested scope is invalid, unknown, or malformed",
            400,
            Some(hint),
        );
        error.redirect = redirect.map(String::into_boxed_str);
        error
    }

    pub fn server_error(hint: &str) -> Self {
        Self::new(
            "server_error",
            format!(
                "The authorization server encountered an unexpected condition which prevented it from fulfilling the request: {hint}"
            ),
            500,
            None,
        )
    }

    pub fn invalid_refresh_token(hint: &str) -> Self {
        Self::new(
            "invalid_grant",
            "The refresh token is invalid.",
            400,
            Some(hint.to_owned()),
        )
    }

    pub fn access_denied(hint: &str, redirect: String) -> Self {
        let mut error = Self::new(
            "access_denied",
            "The resource owner or authorization server denied the request.",
            401,
            Some(hint.to_owned()),
        );
        error.redirect = Some(redirect.into_boxed_str());
        error
    }

    /// `accessDenied()` without a hint or a redirect, as the device code grant throws it.
    pub fn access_denied_plain() -> Self {
        Self::new(
            "access_denied",
            "The resource owner or authorization server denied the request.",
            401,
            None,
        )
    }

    pub fn expired_token(hint: &str) -> Self {
        Self::new(
            "expired_token",
            "The `device_code` has expired and the device authorization session has concluded.",
            400,
            Some(hint.to_owned()),
        )
    }

    pub fn authorization_pending() -> Self {
        Self::new(
            "authorization_pending",
            "The authorization request is still pending as the end user hasn't yet completed the user interaction steps. The client SHOULD repeat the Access Token Request to the token endpoint",
            400,
            Some(String::new()),
        )
    }

    pub fn slow_down() -> Self {
        Self::new(
            "slow_down",
            "The authorization request is still pending and polling should continue, but the interval MUST be increased by 5 seconds for this and all subsequent requests.",
            400,
            Some(String::new()),
        )
    }

    /// `invalidGrant()` with league's default hint.
    pub fn invalid_grant_plain() -> Self {
        Self::invalid_grant("")
    }

    pub fn invalid_grant(hint: &str) -> Self {
        Self::new(
            "invalid_grant",
            "The provided authorization grant (e.g., authorization code, resource owner credentials) or refresh token is invalid, expired, revoked, does not match the redirection URI used in the authorization request, or was issued to another client.",
            400,
            Some(hint.to_owned()),
        )
    }

    pub fn unauthorized_client() -> Self {
        Self::new(
            "unauthorized_client",
            "The authenticated client is not authorized to use this authorization grant type.",
            400,
            None,
        )
    }

    pub fn unsupported_grant_type() -> Self {
        Self::new(
            "unsupported_grant_type",
            "The authorization grant type is not supported by the authorization server.",
            400,
            Some("Check that all required parameters have been provided".to_owned()),
        )
    }

    /// Passport's `loginRequired`.
    pub fn login_required(redirect: String, state: Option<String>) -> Self {
        let mut error = Self::new(
            "login_required",
            "The authorization server requires end-user authentication.",
            401,
            Some("The user is not authenticated".to_owned()),
        );
        error.redirect = Some(redirect.into_boxed_str());
        error.state = Some(state);
        error
    }

    /// Passport's `consentRequired`.
    pub fn consent_required(redirect: String, state: Option<String>) -> Self {
        let mut error = Self::new(
            "consent_required",
            "The authorization server requires end-user consent.",
            401,
            None,
        );
        error.redirect = Some(redirect.into_boxed_str());
        error.state = Some(state);
        error
    }

    /// `generateHttpResponse`: `302` to the redirect URI, else the JSON payload with its status.
    pub fn into_response(self, use_fragment: bool) -> Response {
        let mut payload: Vec<(&str, Option<String>)> = Vec::new();
        if let Some(state) = self.state {
            payload.push(("state", state));
        }
        payload.push(("error", Some(self.error.to_owned())));
        payload.push(("error_description", Some(self.description.clone())));
        if let Some(hint) = &self.hint {
            payload.push(("hint", Some(hint.to_string())));
        }

        if let Some(redirect) = self.redirect {
            let mut redirect = String::from(redirect);
            let delimiter = if use_fragment { '#' } else { '?' };
            redirect.push(if redirect.contains(delimiter) { '&' } else { delimiter });
            redirect.push_str(&build_query(&payload));
            return Response::new(String::new())
                .with_status(302)
                .with_header("location", redirect);
        }

        let mut body = serde_json::Map::new();
        for (key, value) in payload {
            body.insert(
                key.to_owned(),
                value.map_or(serde_json::Value::Null, serde_json::Value::String),
            );
        }
        let response = Response::new(crate::php::json::encode_escaped(&serde_json::Value::Object(body)))
            .with_status(self.status)
            .with_header("content-type", "application/json");

        match self.challenge {
            Some(scheme) => response.with_header("www-authenticate", format!("{scheme} realm=\"OAuth\"")),
            None => response,
        }
    }
}
