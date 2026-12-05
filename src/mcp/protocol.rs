//! `Laravel\Mcp\Server::handle` of laravel/mcp 1.2.1 and its JSON-RPC types (`JsonRpcRequest`,
//! `JsonRpcNotification`, `JsonRpcResponse`, `JsonRpcException`): which message is a request,
//! which a notification, the error each malformed one gets, and the HTTP status
//! `HttpTransport::statusCode` gives an error. A request whose `_meta` names the protocol version
//! or the client capabilities speaks protocol 2026-07-28 (not "legacy"): its `_meta` is checked,
//! `initialize` and `ping` do not exist for it, and its result carries `resultType`, the cache
//! hints and the server info.

use base64::Engine;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use serde_json::{Map, Value, json};

use super::tools;
use crate::models::User;

/// `MetaKey::PROTOCOL_VERSION` and `MetaKey::CLIENT_CAPABILITIES`.
pub const PROTOCOL_VERSION_META: &str = "io.modelcontextprotocol/protocolVersion";
const CLIENT_CAPABILITIES_META: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_INFO_META: &str = "io.modelcontextprotocol/serverInfo";
const SUBSCRIPTION_ID_META: &str = "io.modelcontextprotocol/subscriptionId";

/// `Server::$methods`; `initialize` and `ping` only for a legacy request (`implementsMethod`).
const METHODS: [&str; 12] = [
    "tools/list",
    "tools/call",
    "resources/list",
    "resources/read",
    "resources/templates/list",
    "prompts/list",
    "prompts/get",
    "completion/complete",
    "server/discover",
    "initialize",
    "ping",
    "subscriptions/listen",
];

/// `Server::CACHEABLE_METHODS`: their modern results carry `#[Cacheable]`'s default hints.
const CACHEABLE_METHODS: [&str; 6] = [
    "server/discover",
    "tools/list",
    "prompts/list",
    "resources/list",
    "resources/templates/list",
    "resources/read",
];

/// PHP's `base64_decode($cursor, true)`: the standard alphabet, padding optional.
const CURSOR_BASE64: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// What `HttpTransport::run` sends back.
#[derive(Debug)]
pub enum Reply {
    /// A notification: `202` with an empty body.
    Accepted,
    /// One JSON-RPC response and its status: `200`, or the status of its error code.
    Json { body: String, status: u16 },
    /// A method that yields several messages (`subscriptions/listen`): server-sent events.
    Stream(Vec<String>),
}

/// A `JsonRpcException` before the request id is attached.
#[derive(Debug)]
pub struct Failure {
    code: i64,
    message: String,
    data: Option<Value>,
}

impl Failure {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }

    fn invalid_params(message: impl Into<String>) -> Self {
        Self::new(-32602, message)
    }

    /// `HttpTransport::statusCode`: method not found `404`, internal error `500`, any other `400`.
    fn status(&self) -> u16 {
        match self.code {
            -32601 => 404,
            -32603 => 500,
            _ => 400,
        }
    }
}

/// A request that passed `JsonRpcRequest::from`.
struct Request<'a> {
    id: &'a Value,
    method: &'a str,
    params: &'a Map<String, Value>,
}

impl Request<'_> {
    fn is_legacy(&self) -> bool {
        is_legacy(self.params)
    }

    fn get(&self, key: &str) -> Option<&Value> {
        self.params.get(key).filter(|value| !value.is_null())
    }
}

pub async fn handle(body: &[u8], user: &User) -> laravel::Result<Reply> {
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return Ok(error(
            None,
            &Failure::new(-32700, "Parse error: Invalid JSON was received by the server."),
        ));
    };
    let Some(fields) = object(&message) else {
        return Ok(error(
            None,
            &Failure::new(-32600, "Invalid Request: The request must be a JSON object."),
        ));
    };

    // `array_key_exists('id', ...)`: an `id` of `null` still makes a request, not a notification.
    if !fields.contains_key("id") {
        return Ok(match notification(fields) {
            Ok(()) => Reply::Accepted,
            Err(failure) => error(None, &failure),
        });
    }
    let request = match parse_request(fields) {
        Ok(request) => request,
        Err(failure) => return Ok(error(fields.get("id"), &failure)),
    };
    let id = Some(request.id);

    if !request.is_legacy()
        && let Err(failure) = validate_protocol_meta(request.params)
    {
        return Ok(error(id, &failure));
    }
    if !METHODS.contains(&request.method) || (!request.is_legacy() && matches!(request.method, "initialize" | "ping")) {
        return Ok(error(
            id,
            &Failure::new(-32601, format!("The method [{}] was not found.", request.method)),
        ));
    }

    // `toRequest()` runs for every method, before the method's own checks.
    let arguments = match request.params.get("arguments") {
        None => Map::new(),
        Some(arguments) => match object(arguments) {
            Some(arguments) => arguments.clone(),
            None => {
                return Ok(error(
                    id,
                    &Failure::invalid_params("Invalid params: The [arguments] member must be an object."),
                ));
            }
        },
    };

    if request.method == "subscriptions/listen" {
        return Ok(listen(&request));
    }

    Ok(match dispatch(&request, arguments, user).await? {
        Ok(result) => success(&request, result),
        Err(failure) => error(id, &failure),
    })
}

/// `JsonRpcNotification::from`: checked, then dropped without an answer.
fn notification(fields: &Map<String, Value>) -> Result<(), Failure> {
    if fields.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(Failure::new(
            -32600,
            r#"Invalid Request: Invalid JSON-RPC version. Must be "2.0"."#,
        ));
    }
    if !fields.get("method").is_some_and(Value::is_string) {
        return Err(Failure::new(
            -32600,
            r#"Invalid Request: Invalid or missing "method". Must be a string."#,
        ));
    }
    match fields.get("params") {
        Some(params) if object(params).is_none() => Err(Failure::invalid_params(
            "Invalid params: The [params] member must be an object.",
        )),
        _ => Ok(()),
    }
}

/// `JsonRpcRequest::from`, in its order of checks.
fn parse_request(fields: &Map<String, Value>) -> Result<Request<'_>, Failure> {
    static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);

    let id = fields.get("id").unwrap_or(&Value::Null);
    if !(id.is_string() || id.is_i64()) {
        return Err(Failure::new(
            -32600,
            "Invalid Request: The [id] member must be a string, number.",
        ));
    }
    if fields.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(Failure::new(
            -32600,
            "Invalid Request: The [jsonrpc] member must be exactly [2.0].",
        ));
    }
    let Some(method) = fields.get("method").and_then(Value::as_str) else {
        return Err(Failure::new(
            -32600,
            "Invalid Request: The [method] member is required and must be a string.",
        ));
    };
    let params = match fields.get("params") {
        None => &*EMPTY,
        Some(params) => object(params)
            .ok_or_else(|| Failure::invalid_params("Invalid params: The [params] member must be an object."))?,
    };

    Ok(Request { id, method, params })
}

/// `isObject`: a decoded PHP array that is empty or not a list. JSON `[]` and `{}` both decode to
/// the empty array, and an object keyed `"0"`, `"1"`, ... decodes to a list.
pub(super) fn object(value: &Value) -> Option<&Map<String, Value>> {
    static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);

    match value {
        Value::Array(list) if list.is_empty() => Some(&*EMPTY),
        Value::Object(map) if map.is_empty() || !is_list(map) => Some(map),
        _ => None,
    }
}

fn is_list(map: &Map<String, Value>) -> bool {
    map.keys().enumerate().all(|(index, key)| *key == index.to_string())
}

/// `JsonRpcRequest::meta`: `params._meta` when it is an object.
pub fn meta(params: &Map<String, Value>) -> Option<&Map<String, Value>> {
    params.get("_meta").and_then(object)
}

/// `JsonRpcRequest::isLegacy`: `_meta` names neither the protocol version nor the capabilities.
pub fn is_legacy(params: &Map<String, Value>) -> bool {
    meta(params)
        .is_none_or(|meta| !meta.contains_key(PROTOCOL_VERSION_META) && !meta.contains_key(CLIENT_CAPABILITIES_META))
}

/// `JsonRpcRequest::nameKey`: the parameter the `Mcp-Name` header mirrors.
pub fn name_key(method: &str) -> Option<&'static str> {
    match method {
        "tools/call" | "prompts/get" => Some("name"),
        "resources/read" => Some("uri"),
        _ => None,
    }
}

/// `Server::validateProtocolMeta`: both members present and well-typed, and a version this
/// server speaks.
fn validate_protocol_meta(params: &Map<String, Value>) -> Result<(), Failure> {
    let empty = Map::new();
    let meta = meta(params).unwrap_or(&empty);

    let version = meta.get(PROTOCOL_VERSION_META).filter(|value| value.is_string());
    let capabilities = meta.get(CLIENT_CAPABILITIES_META).and_then(object);
    for (key, valid) in [
        (PROTOCOL_VERSION_META, version.is_some()),
        (CLIENT_CAPABILITIES_META, capabilities.is_some()),
    ] {
        if !valid {
            return Err(Failure::invalid_params(format!(
                "Invalid params: The request [_meta] is missing the required [{key}] member."
            )));
        }
    }

    let requested = version.unwrap_or(&Value::Null);
    if !super::SERVER_PROTOCOL_VERSIONS
        .iter()
        .any(|supported| requested == supported)
    {
        return Err(Failure::new(-32022, "Unsupported protocol version")
            .with_data(json!({ "supported": super::SERVER_PROTOCOL_VERSIONS, "requested": requested })));
    }

    Ok(())
}

/// `runMethodHandle` for every method but `subscriptions/listen`.
async fn dispatch(
    request: &Request<'_>,
    arguments: Map<String, Value>,
    user: &User,
) -> laravel::Result<Result<Value, Failure>> {
    Ok(match request.method {
        "initialize" => Ok(super::initialize(request.params)),
        "server/discover" => Ok(super::discover()),
        "tools/list" => match validate_list(request.params).await? {
            Ok(()) => paginate(request, "tools", tools::visible(user).await?),
            Err(failure) => Err(failure),
        },
        "resources/list" | "resources/templates/list" | "prompts/list" => match validate_list(request.params).await? {
            Ok(()) => {
                let key = match request.method {
                    "resources/list" => "resources",
                    "resources/templates/list" => "resourceTemplates",
                    _ => "prompts",
                };
                paginate(request, key, Vec::new())
            }
            Err(failure) => Err(failure),
        },
        "tools/call" => match validate_string(request.params, "name").await? {
            Ok(()) => call_tool(request.get("name"), arguments, user).await?,
            Err(failure) => Err(failure),
        },
        "resources/read" => match validate_string(request.params, "uri").await? {
            Ok(()) => Err(read_resource(request.get("uri"))),
            Err(failure) => Err(failure),
        },
        "prompts/get" => match validate_string(request.params, "name").await? {
            Ok(()) => Err(match request.get("name").and_then(Value::as_str) {
                Some(name) if php_truthy(name) => Failure::invalid_params(format!("Prompt [{name}] not found.")),
                _ => Failure::invalid_params("Missing [name] parameter."),
            }),
            Err(failure) => Err(failure),
        },
        "completion/complete" => Err(Failure::new(-32601, "Server does not support completions capability.")),
        _ => Ok(json!({})),
    })
}

/// `Listen::handle`: the acknowledgement, then the result, both keyed by the request id.
fn listen(request: &Request<'_>) -> Reply {
    let acknowledged = json!({
        "jsonrpc": "2.0",
        "method": "notifications/subscriptions/acknowledged",
        "params": { "_meta": { SUBSCRIPTION_ID_META: request.id }, "notifications": {} },
    });
    let result = json!({ "_meta": { SUBSCRIPTION_ID_META: request.id } });
    let response = json!({ "jsonrpc": "2.0", "id": request.id, "result": decorate(request, result) });

    Reply::Stream(vec![encode(&acknowledged), encode(&response)])
}

/// `CallTool::handle`: the tool must be one the user may see; its outcome is always a result.
async fn call_tool(
    name: Option<&Value>,
    arguments: Map<String, Value>,
    user: &User,
) -> laravel::Result<Result<Value, Failure>> {
    let Some(Value::String(name)) = name else {
        return Ok(Err(Failure::invalid_params("Missing [name] parameter.")));
    };
    let Some(tool) = tools::find(name, user).await? else {
        return Ok(Err(Failure::invalid_params(format!("Tool [{name}] not found."))));
    };

    let (text, is_error) = tools::call(tool, arguments, user).await;

    Ok(Ok(
        json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }),
    ))
}

/// `ReadResource::handle` on a server without resources: a falsy uri is missing, any other
/// unknown; a non-empty string uri rides along as the error's data.
fn read_resource(uri: Option<&Value>) -> Failure {
    let uri = uri.and_then(Value::as_str);
    let failure = match uri {
        Some(uri) if php_truthy(uri) => Failure::invalid_params(format!("Resource [{uri}] not found.")),
        _ => Failure::invalid_params("Missing [uri] parameter."),
    };

    match uri {
        Some(uri) if !uri.is_empty() => failure.with_data(json!({ "uri": uri })),
        _ => failure,
    }
}

/// A PHP string in boolean context: `""` and `"0"` are false.
fn php_truthy(text: &str) -> bool {
    !text.is_empty() && text != "0"
}

/// `$request->validate(['cursor' => ['nullable', 'string'], 'per_page' => ['nullable',
/// 'integer:strict', 'min:1']])` of the list methods.
async fn validate_list(params: &Map<String, Value>) -> laravel::Result<Result<(), Failure>> {
    let mut messages = Vec::new();
    if let Some(cursor) = params.get("cursor").filter(|value| !value.is_null())
        && !cursor.is_string()
    {
        messages.push(rule_message("validation.string", "cursor", None).await?);
    }
    if let Some(per_page) = params.get("per_page").filter(|value| !value.is_null()) {
        if !per_page.is_i64() {
            messages.push(rule_message("validation.integer", "per_page", None).await?);
        }
        if size(per_page) < 1.0 {
            messages.push(rule_message("validation.min.numeric", "per_page", Some("1")).await?);
        }
    }

    Ok(failed_validation(messages))
}

/// `$request->validate([$key => ['nullable', 'string']])`.
async fn validate_string(params: &Map<String, Value>, key: &str) -> laravel::Result<Result<(), Failure>> {
    let invalid = params
        .get(key)
        .is_some_and(|value| !value.is_null() && !value.is_string());
    let messages = if invalid {
        vec![rule_message("validation.string", key, None).await?]
    } else {
        Vec::new()
    };

    Ok(failed_validation(messages))
}

/// `ValidationMessages::from`: every message, joined by a space, as invalid params.
fn failed_validation(messages: Vec<String>) -> Result<(), Failure> {
    if messages.is_empty() {
        Ok(())
    } else {
        Err(Failure::invalid_params(messages.join(" ")))
    }
}

/// The validator's message: the rule's line in the app locale, the attribute as Laravel shows a
/// key without a translation (`per_page` is "per page").
async fn rule_message(key: &str, attribute: &str, min: Option<&str>) -> laravel::Result<String> {
    let attribute = attribute.replace('_', " ");
    let mut replace = vec![("attribute", attribute.as_str())];
    if let Some(min) = min {
        replace.push(("min", min));
    }

    crate::localization::trans_with(key, &replace).await
}

/// `Validator::getSize` of an attribute with a numeric rule: a numeric value is its number, a list
/// its length, anything else the length of its string form.
fn size(value: &Value) -> f64 {
    if let Some(number) = crate::php::validate::number(Some(value)) {
        return number;
    }
    match value {
        Value::Array(list) => list.len() as f64,
        Value::Object(map) => map.len() as f64,
        Value::String(text) => text.chars().count() as f64,
        Value::Bool(true) => 1.0,
        _ => 0.0,
    }
}

/// `CursorPaginator::paginate` with `ServerContext::perPage`; validation has made `per_page` a
/// positive integer and `cursor` a string.
fn paginate(request: &Request<'_>, key: &str, items: Vec<Value>) -> Result<Value, Failure> {
    let per_page = request
        .get("per_page")
        .and_then(Value::as_i64)
        .unwrap_or(super::PAGE_LENGTH)
        .min(super::PAGE_LENGTH);
    let offset = request.get("cursor").and_then(Value::as_str).map_or(0, cursor_offset);

    let count = items.len() as i64;
    let start = offset.min(count);
    let end = start.saturating_add(per_page).min(count);
    let page: Vec<Value> = items
        .into_iter()
        .skip(start as usize)
        .take((end - start) as usize)
        .collect();

    let mut result = Map::new();
    result.insert(key.to_owned(), Value::Array(page));
    if count > offset.saturating_add(per_page) {
        let next = json!({ "offset": offset.saturating_add(per_page) }).to_string();
        result.insert("nextCursor".to_owned(), Value::String(CURSOR_BASE64.encode(next)));
    }

    Ok(Value::Object(result))
}

/// `getStartOffsetFromCursor`: `max(0, (int) $data['offset'])` of the decoded cursor, else 0.
fn cursor_offset(cursor: &str) -> i64 {
    let Ok(decoded) = CURSOR_BASE64.decode(cursor) else {
        return 0;
    };
    let offset = match serde_json::from_slice::<Value>(&decoded) {
        Ok(Value::Object(data)) => data.get("offset").map_or(0, php_int),
        _ => 0,
    };

    offset.max(0)
}

/// PHP's `(int)` cast of a decoded JSON value.
pub(super) fn php_int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number.as_i64().unwrap_or_else(|| {
            number
                .as_f64()
                .filter(|float| float.is_finite())
                .map_or(0, |float| float as i64)
        }),
        Value::String(text) => crate::php::int_cast(text),
        Value::Bool(flag) => i64::from(*flag),
        Value::Array(list) => i64::from(!list.is_empty()),
        Value::Object(map) => i64::from(!map.is_empty()),
        Value::Null => 0,
    }
}

/// A scalar the way PHP's string interpolation writes it; `None` for an array.
pub(super) fn php_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(match number.as_f64() {
            Some(float) if !number.is_i64() && !number.is_u64() => php_float(float),
            _ => number.to_string(),
        }),
        Value::Bool(true) => Some("1".to_owned()),
        Value::Bool(false) | Value::Null => Some(String::new()),
        Value::Array(_) | Value::Object(_) => None,
    }
}

/// `(string) $float` under PHP 8: the shortest round-trip form, `1` for `1.0`.
fn php_float(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        value.to_string()
    }
}

/// `Server::send` of a result: a modern request's result gets `resultType`, the cache hints of a
/// cacheable method and the server info in its `_meta`.
fn success(request: &Request<'_>, result: Value) -> Reply {
    let result = decorate(request, result);

    Reply::Json {
        body: encode(&json!({ "jsonrpc": "2.0", "id": request.id, "result": result })),
        status: 200,
    }
}

fn decorate(request: &Request<'_>, result: Value) -> Value {
    if request.is_legacy() {
        return result;
    }
    let mut result = match result {
        Value::Object(result) => result,
        _ => Map::new(),
    };
    let meta = result.entry("_meta").or_insert_with(|| json!({}));
    if let Value::Object(meta) = meta {
        meta.insert(SERVER_INFO_META.to_owned(), super::implementation());
    }

    let mut decorated = Map::new();
    decorated.insert("resultType".to_owned(), json!("complete"));
    let cacheable = CACHEABLE_METHODS.contains(&request.method)
        && request.get("inputResponses").is_none()
        && request.get("requestState").is_none();
    if cacheable {
        // `#[Cacheable]`'s defaults: no `Cacheable` attribute or hint on `EinundzwanzigServer`.
        decorated.insert("ttlMs".to_owned(), json!(0));
        decorated.insert("cacheScope".to_owned(), json!("private"));
    }
    decorated.extend(result);

    Value::Object(decorated)
}

/// `JsonRpcResponse::error`: the id only when it is a string or an integer.
fn error(id: Option<&Value>, failure: &Failure) -> Reply {
    let mut error = json!({ "code": failure.code, "message": failure.message });
    if let Some(data) = &failure.data {
        error["data"] = data.clone();
    }
    let mut response = Map::new();
    response.insert("jsonrpc".to_owned(), json!("2.0"));
    if let Some(id) = id.filter(|id| id.is_string() || id.is_i64()) {
        response.insert("id".to_owned(), id.clone());
    }
    response.insert("error".to_owned(), error);

    Reply::Json {
        body: encode(&Value::Object(response)),
        status: failure.status(),
    }
}

/// `json_encode($response, JSON_UNESCAPED_UNICODE)`: unlike the tool texts, slashes are escaped.
fn encode(value: &Value) -> String {
    crate::php::json::encode(value).replace('/', "\\/")
}
