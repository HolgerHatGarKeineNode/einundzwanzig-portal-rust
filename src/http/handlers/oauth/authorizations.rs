//! Passport's `AuthorizationController` and its approve and deny controllers: the consent page of
//! the authorization code flow and the user's answer.

use laravel::auth::Auth;
use laravel::inertia;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value};

use super::authorization;
use crate::http::middleware::to_login;
use crate::models::User;
use crate::oauth::authorization::{AuthorizationRequest, complete, has_granted_scopes, validate};
use crate::oauth::{OAuthError, scopes_for};
use crate::php::validate::filled;

pub const AUTH_TOKEN: &str = "authToken";
const AUTH_REQUEST: &str = "authRequest";
const PROMPTED_FOR_LOGIN: &str = "promptedForLogin";

#[laravel::query]
pub struct AuthorizationQuery {
    response_type: Option<Value>,
    client_id: Option<Value>,
    redirect_uri: Option<Value>,
    state: Option<Value>,
    scope: Option<Value>,
    code_challenge: Option<Value>,
    code_challenge_method: Option<Value>,
    prompt: Option<Value>,
}

impl AuthorizationQuery {
    fn into_map(self) -> Map<String, Value> {
        let fields = [
            ("response_type", self.response_type),
            ("client_id", self.client_id),
            ("redirect_uri", self.redirect_uri),
            ("state", self.state),
            ("scope", self.scope),
            ("code_challenge", self.code_challenge),
            ("code_challenge_method", self.code_challenge_method),
            ("prompt", self.prompt),
        ];

        fields
            .into_iter()
            .filter_map(|(name, value)| value.map(|value| (name.to_owned(), value)))
            .collect()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConsentPage {
    client: ConsentClient,
    user_email: String,
    scopes: Vec<ConsentScope>,
    auth_token: String,
    csrf_token: String,
    action: String,
}

#[derive(Serialize)]
struct ConsentClient {
    id: String,
    name: String,
}

#[derive(Serialize)]
struct ConsentScope {
    id: &'static str,
    description: &'static str,
}

/// `GET /oauth/authorize`: the request validated, then the login, an automatic approval for scopes
/// the user granted before, or the consent page.
pub async fn show(
    auth: Auth<User>,
    Query(query): Query<AuthorizationQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let query = query.into_map();
    let use_fragment = query.get("response_type").and_then(Value::as_str) == Some("token");
    let header = authorization(&request);
    let (mut auth_request, client) = match validate(&query, header.as_deref()).await? {
        Ok(validated) => validated,
        Err(error) => return Ok(error.into_response(use_fragment)),
    };

    let mut prompt: Vec<String> = match query.get("prompt") {
        Some(Value::String(prompt)) => prompt
            .split(' ')
            .map(|value| crate::php::trim(value).to_owned())
            .filter(|value| !value.is_empty())
            .collect(),
        _ => Vec::new(),
    };
    if prompt.iter().any(|value| value == "none") {
        prompt = vec!["none".to_owned()];
    }
    let prompts = |name: &str| prompt.iter().any(|value| value == name);
    let session = request.session()?;

    if !auth.check().await? {
        if prompts("none") {
            let state = auth_request.state.clone();
            return Ok(OAuthError::login_required(auth_request.final_redirect_uri(), state).into_response(false));
        }
        session.put(PROMPTED_FOR_LOGIN, true);
        return to_login(&request);
    }
    if prompts("login") && !session.get::<bool>(PROMPTED_FOR_LOGIN).unwrap_or(false) {
        auth.logout().await?;
        session.regenerate_token()?;
        session.put(PROMPTED_FOR_LOGIN, true);
        return to_login(&request);
    }
    session.forget(PROMPTED_FOR_LOGIN);

    let user = auth
        .user()
        .await?
        .ok_or_else(|| laravel::Error::msg("the user signed out during the authorization request"))?;
    auth_request.user_id = Some(user.id);
    let scopes = scopes_for(&auth_request.scopes);
    let scope_ids: Vec<&str> = scopes.iter().map(|(id, _)| *id).collect();

    if !prompts("consent") && has_granted_scopes(user.id, &client, &scope_ids).await? {
        return complete(&auth_request, true).await;
    }
    if prompts("none") {
        let state = auth_request.state.clone();
        return Ok(OAuthError::consent_required(auth_request.final_redirect_uri(), state).into_response(false));
    }

    let auth_token = laravel::str::random(16);
    session.put(AUTH_TOKEN, &auth_token);
    session.put(AUTH_REQUEST, &auth_request);

    Ok(inertia::render(
        "Auth/OAuthAuthorize",
        ConsentPage {
            client: ConsentClient {
                id: client.id.to_string(),
                name: client.name,
            },
            user_email: user.email_address().await?.unwrap_or_default(),
            scopes: scopes
                .into_iter()
                .map(|(id, description)| ConsentScope { id, description })
                .collect(),
            auth_token,
            csrf_token: session.token(),
            action: crate::http::url::to("oauth/authorize"),
        },
    )
    .into_response())
}

#[laravel::query]
pub struct AuthTokenQuery {
    auth_token: Option<Value>,
}

/// `POST /oauth/authorize`: the user approved; back to the client with a code.
pub async fn store(Query(query): Query<AuthTokenQuery>, request: Request) -> laravel::Result<Response> {
    answer(query, &request, true).await
}

/// `DELETE /oauth/authorize`: the user denied; back to the client with `access_denied`.
pub async fn destroy(Query(query): Query<AuthTokenQuery>, request: Request) -> laravel::Result<Response> {
    answer(query, &request, false).await
}

async fn answer(query: AuthTokenQuery, request: &Request, approved: bool) -> laravel::Result<Response> {
    let auth_request: AuthorizationRequest = pull_from_session(query, request, AUTH_REQUEST)?
        .ok_or_else(|| laravel::Error::msg("Authorization request was not present in the session."))?;

    complete(&auth_request, approved).await
}

/// `RetrievesAuthRequestFromSession` and `RetrievesDeviceCodeFromSession`: the posted
/// `auth_token` must be the one the consent page got, or both session entries are dropped and
/// the answer is `403`. Then the pending request is taken from the session.
pub fn pull_from_session<T: serde::de::DeserializeOwned>(
    query: AuthTokenQuery,
    request: &Request,
    key: &str,
) -> laravel::Result<Option<T>> {
    let session = request.session()?;
    let body: Map<String, Value> = request.parse().unwrap_or_default();
    // `$request->input('auth_token')`: the body over the query string.
    let posted = body.get("auth_token").cloned().or(query.auth_token);
    let matches = filled(posted.as_ref())
        && session.pull::<String>(AUTH_TOKEN).as_deref() == posted.as_ref().and_then(Value::as_str);
    if !matches {
        session.forget(AUTH_TOKEN);
        session.forget(key);
        return Err(laravel::abort_with(
            403,
            "The provided auth token for the request is different from the session auth token.",
        ));
    }

    Ok(session.pull::<T>(key))
}
