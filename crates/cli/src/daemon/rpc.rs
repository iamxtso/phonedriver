//! JSON-RPC 2.0 framing, one object per line (`docs/protocol.md` section 1).

use phonedriver_core::error::Error;
use serde::Deserialize;
use serde_json::{Value, json};

pub const PARSE_ERROR: i32 = -32700;
pub const INVALID_REQUEST: i32 = -32600;
pub const METHOD_NOT_FOUND: i32 = -32601;
pub const INVALID_PARAMS: i32 = -32602;
pub const VERSION_MISMATCH: i32 = -32010;
pub const SCOPE_MISMATCH: i32 = -32039;

#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: i32,
    pub message: String,
    pub data: Value,
}

impl RpcError {
    pub fn new(code: i32, message: impl Into<String>, data: Value) -> RpcError {
        RpcError {
            code,
            message: message.into(),
            data,
        }
    }

    pub fn invalid_params(message: impl Into<String>) -> RpcError {
        RpcError::new(INVALID_PARAMS, message, Value::Null)
    }

    pub fn to_json(&self) -> Value {
        json!({"code": self.code, "message": self.message, "data": self.data})
    }
}

impl From<Error> for RpcError {
    fn from(e: Error) -> RpcError {
        let v = e.to_rpc();
        RpcError {
            code: e.rpc_code(),
            message: e.to_string(),
            data: v["data"].clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct Request {
    #[serde(default)]
    pub id: Value,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

pub fn parse(line: &str) -> Result<Request, RpcError> {
    let v: Value = serde_json::from_str(line)
        .map_err(|e| RpcError::new(PARSE_ERROR, format!("not JSON: {e}"), Value::Null))?;
    serde_json::from_value(v).map_err(|e| {
        RpcError::new(
            INVALID_REQUEST,
            format!("not a JSON-RPC request: {e}"),
            Value::Null,
        )
    })
}

/// A client's word that it no longer wants the reply to the call running on this connection (decision D1223). It is
/// a notification: no reply goes back, and one that arrives after the call ended is dropped.
pub fn is_cancel(line: &str) -> bool {
    serde_json::from_str::<Value>(line)
        .is_ok_and(|v| v["method"] == "cancel" && v.get("id").is_none())
}

/// A `screen` reply without debug files as three JSON pieces: the bytes before the PNG, the PNG base64 text, and the
/// bytes after it (including the newline). None for every other reply shape.
pub fn screen_response<'a>(
    id: &Value,
    result: &'a Result<Value, RpcError>,
) -> Option<(String, &'a str, String)> {
    let Ok(r) = result else {
        return None;
    };
    let obj = r.as_object()?;
    if obj.len() != 5
        || !obj
            .get("debug")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        || !obj
            .get("warnings")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
    {
        return None;
    }
    let png = obj.get("png").and_then(Value::as_str)?;
    let width = obj.get("width").and_then(Value::as_u64)?;
    let height = obj.get("height").and_then(Value::as_u64)?;
    let id = serde_json::to_string(id).ok()?;
    let mut head = String::with_capacity(id.len() + 96);
    head.push_str("{\"id\":");
    head.push_str(&id);
    head.push_str(",\"jsonrpc\":\"2.0\",\"result\":{\"debug\":[],\"height\":");
    head.push_str(&height.to_string());
    head.push_str(",\"png\":\"");
    let mut tail = format!("\",\"warnings\":[],\"width\":{}", width);
    tail.push_str("}}\n");
    Some((head, png, tail))
}

pub fn reply(id: &Value, result: Result<Value, RpcError>) -> String {
    if let Ok(r) = &result
        && let Some(obj) = r.as_object()
        && obj.len() == 5
        && obj
            .get("debug")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        && obj
            .get("warnings")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        && let (Some(png), Some(width), Some(height)) = (
            obj.get("png").and_then(Value::as_str),
            obj.get("width").and_then(Value::as_u64),
            obj.get("height").and_then(Value::as_u64),
        )
        && png
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
    {
        let id = serde_json::to_string(id).unwrap_or_else(|_| "null".into());
        let mut out = String::with_capacity(png.len() + id.len() + 128);
        out.push_str("{\"id\":");
        out.push_str(&id);
        out.push_str(",\"jsonrpc\":\"2.0\",\"result\":{\"debug\":[],\"height\":");
        out.push_str(&height.to_string());
        out.push_str(",\"png\":\"");
        out.push_str(png);
        out.push_str("\",\"warnings\":[],\"width\":");
        out.push_str(&width.to_string());
        out.push_str("}}");
        return out;
    }
    let hint = match &result {
        Ok(r) => r
            .get("png")
            .and_then(Value::as_str)
            .map_or(0, |png| png.len() + 1024)
            .max(
                r.get("data_b64")
                    .and_then(Value::as_str)
                    .map_or(0, |data| data.len() + 1024),
            )
            .max(r.get("debug").and_then(Value::as_array).map_or(0, |files| {
                files
                    .iter()
                    .filter_map(|f| f.get("png").and_then(Value::as_str))
                    .map(|png| png.len() + 256)
                    .sum::<usize>()
                    + 1024
            })),
        Err(_) => 0,
    };
    let body = match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e.to_json()}),
    };
    let mut out = Vec::with_capacity(hint.max(64 * 1024));
    serde_json::to_writer(&mut out, &body).expect("a JSON value serializes");
    String::from_utf8(out).expect("JSON is UTF-8")
}

/// Keys every device method takes beside its own: `wire::Common`'s, and the `session` the client adds to each call.
const COMMON: [&str; 3] = ["device", "display", "session"];

/// A method's params. A key the method does not read is refused by name: an option that does nothing would
/// otherwise answer `ok`.
pub fn params<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T, RpcError> {
    known(v).map_err(|e| match e {
        Unknown::Parse(e) => RpcError::invalid_params(e.to_string()),
        Unknown::Keys(why) => RpcError::invalid_params(why),
    })
}

/// Params read with `params`, keeping serde's error apart for callers that word it themselves.
pub fn known<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T, Unknown> {
    let v = if v.is_null() { json!({}) } else { v.clone() };
    let mut extra = Vec::new();
    let parsed = serde_ignored::deserialize(v, |path| {
        let path = path.to_string();
        if !COMMON.contains(&path.as_str()) {
            extra.push(format!("`{path}`"));
        }
    })
    .map_err(Unknown::Parse)?;
    if extra.is_empty() {
        Ok(parsed)
    } else {
        Err(Unknown::Keys(format!(
            "no such option: {}. `phonedriver --help` and docs/protocol.md list each method's options.",
            extra.join(", ")
        )))
    }
}

pub enum Unknown {
    Parse(serde_json::Error),
    Keys(String),
}
