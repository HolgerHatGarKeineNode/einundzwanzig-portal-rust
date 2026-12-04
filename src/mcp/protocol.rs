//! `Laravel\Mcp\Server::handle` and its JSON-RPC types (`JsonRpcRequest`, `JsonRpcNotification`,
//! `JsonRpcResponse`, `JsonRpcException`): which message is a request, which a notification, and
//! the error each malformed one gets. The PHP classes declare `strict_types`, so a parameter of the
//! wrong JSON type is a `TypeError`, which the server answers as an internal error.

use base64::Engine;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use serde_json::{Map, Value, json};

use super::tools;
use crate::models::User;

/// `Server::handle`'s answer to a `Throwable` while `app.debug` is off.
const INTERNAL_ERROR: &str = "Something went wrong while processing the request.";

/// PHP's `base64_decode($cursor, true)`: the standard alphabet, padding optional.
const CURSOR_BASE64: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// What the transport sends back: a JSON body (`200`), or nothing for a notification (`202`), and
/// the `MCP-Session-Id` an `initialize` hands out.
#[derive(Debug)]
pub struct Reply {
    pub body: Option<String>,
    pub session_id: Option<String>,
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

    fn internal() -> Self {
        Self::new(-32603, INTERNAL_ERROR)
    }
}

pub async fn handle(body: &[u8], user: &User) -> laravel::Result<Reply> {
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return Ok(error(
            None,
            &Failure::new(-32700, "Parse error: Invalid JSON was received by the server."),
        ));
    };

    // `isset($jsonRequest['id'])`: only an object with a non-null `id` is a request.
    let request = match &message {
        Value::Object(map) if map.get("id").is_some_and(|id| !id.is_null()) => map,
        _ => return Ok(notification(&message).map_or_else(|failure| error(None, &failure), |()| silent())),
    };

    let id = request.get("id").cloned().unwrap_or_default();
    let (method, params) = match parse_request(request) {
        Ok(parsed) => parsed,
        Err(failure) => return Ok(error(Some(&id), &failure)),
    };

    if method == "initialize" {
        return Ok(match super::initialize(params) {
            Ok(result) => Reply {
                body: Some(encode(&json!({ "jsonrpc": "2.0", "id": id, "result": result }))),
                session_id: Some(laravel::str::uuid().to_string()),
            },
            Err(failure) => error(Some(&id), &failure),
        });
    }

    Ok(match dispatch(method, params, user).await? {
        Ok(result) => success(&id, result),
        Err(failure) => error(Some(&id), &failure),
    })
}

/// `JsonRpcNotification::from`: checked, then dropped without an answer.
fn notification(message: &Value) -> Result<(), Failure> {
    let fields = match message {
        Value::Object(map) => Some(map),
        // A JSON list is a PHP array without these keys.
        Value::Array(_) => None,
        // `from(array $jsonRequest)` given a scalar or `null`.
        _ => return Err(Failure::internal()),
    };
    let field = |key: &str| fields.and_then(|map| map.get(key));

    if field("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(Failure::new(
            -32600,
            r#"Invalid Request: Invalid JSON-RPC version. Must be "2.0"."#,
        ));
    }
    if !field("method").is_some_and(Value::is_string) {
        return Err(Failure::new(
            -32600,
            r#"Invalid Request: Invalid or missing "method". Must be a string."#,
        ));
    }
    match field("params") {
        None | Some(Value::Null | Value::Object(_) | Value::Array(_)) => Ok(()),
        Some(_) => Err(Failure::internal()),
    }
}

/// `JsonRpcRequest::from`, in its order of checks.
fn parse_request(request: &Map<String, Value>) -> Result<(&str, &Map<String, Value>), Failure> {
    static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);

    let id = request.get("id");
    if !id.is_some_and(|id| id.is_string() || id.is_i64()) {
        return Err(Failure::new(
            -32600,
            "Invalid Request: The [id] member must be a string, number.",
        ));
    }
    if request.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(Failure::new(
            -32600,
            "Invalid Request: The [jsonrpc] member must be exactly [2.0].",
        ));
    }
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        return Err(Failure::new(
            -32600,
            "Invalid Request: The [method] member is required and must be a string.",
        ));
    };
    let params = match request.get("params") {
        None => &*EMPTY,
        Some(params) => object(params)
            .ok_or_else(|| Failure::new(-32602, "Invalid params: The [params] member must be an object."))?,
    };

    Ok((method, params))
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

/// `runMethodHandle` for every method but `initialize`.
async fn dispatch(method: &str, params: &Map<String, Value>, user: &User) -> laravel::Result<Result<Value, Failure>> {
    const METHODS: [&str; 9] = [
        "tools/list",
        "tools/call",
        "resources/list",
        "resources/read",
        "resources/templates/list",
        "prompts/list",
        "prompts/get",
        "completion/complete",
        "ping",
    ];
    if !METHODS.contains(&method) {
        return Ok(Err(Failure::new(
            -32601,
            format!("The method [{method}] was not found."),
        )));
    }

    // `toRequest()` runs for every method, before the method's own checks.
    let arguments = match params.get("arguments") {
        None => &Map::new(),
        Some(arguments) => match object(arguments) {
            Some(arguments) => arguments,
            None => {
                return Ok(Err(Failure::new(
                    -32602,
                    "Invalid params: The [arguments] member must be an object.",
                )));
            }
        },
    };
    let param = |key: &str| params.get(key).filter(|value| !value.is_null());

    Ok(match method {
        "tools/list" => tools::visible(user)
            .await
            .map(|tools| paginate(params, "tools", tools))?,
        "tools/call" => call_tool(param("name"), arguments, user).await?,
        "resources/list" => paginate(params, "resources", Vec::new()),
        "resources/templates/list" => paginate(params, "resourceTemplates", Vec::new()),
        "prompts/list" => paginate(params, "prompts", Vec::new()),
        "resources/read" => missing_or_unknown(param("uri"), -32002, "uri", "Resource"),
        "prompts/get" => missing_or_unknown(param("name"), -32602, "name", "Prompt"),
        "completion/complete" => Err(Failure::new(-32601, "Server does not support completions capability.")),
        _ => Ok(json!({})),
    })
}

/// `CallTool::handle`: the tool must be one the user may see; its outcome is always a result.
async fn call_tool(
    name: Option<&Value>,
    arguments: &Map<String, Value>,
    user: &User,
) -> laravel::Result<Result<Value, Failure>> {
    let Some(name) = name else {
        return Ok(Err(Failure::new(-32602, "Missing [name] parameter.")));
    };
    let tool = match name {
        Value::String(name) => tools::find(name, user).await?,
        _ => None,
    };
    let Some(tool) = tool else {
        // "Tool [{$name}] not found." interpolates the name; an array there is PHP's
        // "Array to string conversion" warning, which Laravel raises as an exception.
        return Ok(Err(match php_string(name) {
            Some(name) => Failure::new(-32602, format!("Tool [{name}] not found.")),
            None => Failure::internal(),
        }));
    };

    let (text, is_error) = tools::call(tool, arguments.clone(), user).await;

    Ok(Ok(
        json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }),
    ))
}

/// `resolveResource` and `resolvePrompt` on a server with neither: a blank key is missing, any
/// other is unknown. The `?string` parameter rejects any other JSON type.
fn missing_or_unknown(value: Option<&Value>, code: i64, key: &str, kind: &str) -> Result<Value, Failure> {
    match value {
        None => Err(Failure::new(code, format!("Missing [{key}] parameter."))),
        Some(Value::String(text)) if text.is_empty() || text == "0" => {
            Err(Failure::new(code, format!("Missing [{key}] parameter.")))
        }
        Some(Value::String(text)) => Err(Failure::new(code, format!("{kind} [{text}] not found."))),
        Some(_) => Err(Failure::internal()),
    }
}

/// `CursorPaginator::paginate` with `ServerContext::perPage`: `per_page` must be a PHP int and
/// `cursor` a string, else the typed signatures throw.
fn paginate(params: &Map<String, Value>, key: &str, items: Vec<Value>) -> Result<Value, Failure> {
    let per_page = match params.get("per_page").filter(|value| !value.is_null()) {
        None => super::PAGE_LENGTH,
        Some(value) => value.as_i64().ok_or_else(Failure::internal)?.min(super::PAGE_LENGTH),
    };
    let offset = match params.get("cursor").filter(|value| !value.is_null()) {
        None => 0,
        Some(Value::String(cursor)) => cursor_offset(cursor),
        Some(_) => return Err(Failure::internal()),
    };

    let count = items.len() as i64;
    let start = offset.min(count);
    let end = if per_page >= 0 {
        start.saturating_add(per_page).min(count)
    } else {
        (count + per_page).max(start)
    };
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

fn success(id: &Value, result: Value) -> Reply {
    Reply {
        body: Some(encode(&json!({ "jsonrpc": "2.0", "id": id, "result": result }))),
        session_id: None,
    }
}

fn silent() -> Reply {
    Reply {
        body: None,
        session_id: None,
    }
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

    Reply {
        body: Some(encode(&Value::Object(response))),
        session_id: None,
    }
}

/// `json_encode($response, JSON_UNESCAPED_UNICODE)`: unlike the tool texts, slashes are escaped.
fn encode(value: &Value) -> String {
    crate::php::json::encode(value).replace('/', "\\/")
}
