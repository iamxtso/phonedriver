//! The MCP server on stdio: `snapshot`, `screen`, `act` and `devices`, all answered by the daemon.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::ExitCode;

use base64::Engine;
use phonedriver_core::element::Ref;
use phonedriver_core::error::Direction;
use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, watch};

use crate::client::{CANCEL, Client, DOING, Failure};
use crate::commands;
use crate::output;
use crate::wire::{Action, PinchDirection, PointJson, SetField, Target};

const TOOLS: &str = "snapshot, screen, act, devices";

const INSTRUCTIONS: &str = "Read the screen with snapshot, then act on it. Use screen when the text is not enough. Call devices for ids. Each tool's description explains its parameters.";

fn target_schema(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

fn action_defs() -> Value {
    let target =
        target_schema("Target: `@eN` ref, `#id`, `x,y` point or text. Read `snapshot` first.");
    let key = json!({
        "oneOf": [
            {"type": "string", "description": "Key name or code."},
            {"type": "array", "items": {"type": "string", "description": "Key name or code."}, "minItems": 1, "description": "Keys to press in order."}
        ],
        "description": "Key name or code, or an array for a sequence or chord."
    });
    let dir = json!({"type": "string", "enum": ["up", "down", "left", "right"], "description": "Direction to reveal content: `up`, `down`, `left` or `right`."});
    json!({
        "action": {
            "description": "One action. Set `kind` and its fields.",
            "oneOf": [
                {"title": "tap", "type": "object", "additionalProperties": false,
                 "required": ["kind", "target"],
                 "properties": {
                    "kind": {"const": "tap", "description": "Tap an element or point."},
                    "target": target.clone(),
                    "count": {"type": "integer", "minimum": 1, "maximum": 10, "description": "Tap count, 1 to 10. Taps are 80 ms apart. Default 1."},
                    "long": {"type": "integer", "minimum": 1, "maximum": 10000, "description": "Hold time in ms, 1 to 10000. Use for a long press."}}},
                {"title": "type", "type": "object", "additionalProperties": false,
                 "required": ["kind", "text"],
                 "properties": {
                    "kind": {"const": "type", "description": "Type text or clear a field."},
                    "text": {"type": "string", "description": "Text to type. Use empty `text` with `into` to clear."},
                    "into": {"type": "string", "description": "Field to focus before typing. Empty `text` clears it."},
                    "secret": {"type": "boolean", "description": "Set true to mask the value in replies and logs."}}},
                {"title": "press", "type": "object", "additionalProperties": false,
                 "required": ["kind", "key"],
                 "properties": {
                    "kind": {"const": "press", "description": "Press one or more keys."},
                    "key": key,
                    "hold_ms": {"type": "integer", "minimum": 1, "description": "Hold time in ms, 1 or more. Use for a long press or repeat."},
                    "delay_ms": {"type": "integer", "minimum": 0, "description": "Delay in ms between sequential keys. Do not use with `chord`."},
                    "chord": {"type": "boolean", "description": "Set true to press all keys together. Do not set `delay_ms`."}}},
                {"title": "swipe", "type": "object", "additionalProperties": false,
                 "required": ["kind", "from", "to"],
                 "properties": {
                    "kind": {"const": "swipe", "description": "Swipe between two points."},
                    "from": {"type": "string", "description": "Start point as `x,y`."},
                    "to": {"type": "string", "description": "End point as `x,y`."},
                    "ms": {"type": "integer", "minimum": 1, "description": "Duration in ms. Default 300."}}},
                {"title": "drag", "type": "object", "additionalProperties": false,
                 "required": ["kind", "from", "to"],
                 "properties": {
                    "kind": {"const": "drag", "description": "Drag one target to another."},
                    "from": target_schema("Start target: `@eN` ref, `#id`, `x,y` point or text."),
                    "to": target_schema("End target: `@eN` ref, `#id`, `x,y` point or text."),
                    "ms": {"type": "integer", "minimum": 1, "description": "Move duration in ms. Default is native drag timing."}}},
                {"title": "scroll", "type": "object", "additionalProperties": false,
                 "required": ["kind", "direction"],
                 "properties": {
                    "kind": {"const": "scroll", "description": "Scroll a list."},
                    "direction": dir,
                    "until": target_schema("Target to stop at: `@eN` ref, `#id`, `x,y` point or text.")}},
                {"title": "set", "type": "object", "additionalProperties": false,
                 "required": ["kind", "fields"],
                 "properties": {
                    "kind": {"const": "set", "description": "Fill form fields and read them back."},
                    "fields": {
                        "type": "array",
                        "minItems": 1,
                        "description": "Field updates in order. Stop at the first failure.",
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["field", "value"],
                            "properties": {
                                "field": target_schema("Field target: `@eN` ref, `#id` or label."),
                                "value": {"type": "string", "description": "Value to set. Use `on` or `off` for switches and checkboxes."},
                                "secret": {"type": "boolean", "description": "Set true to mask the value in replies and logs."}
                            }
                        }
                    }
                 }},
                {"title": "pinch", "type": "object", "additionalProperties": false,
                 "required": ["kind", "direction"],
                 "properties": {
                    "kind": {"const": "pinch", "description": "Pinch with two fingers."},
                    "direction": {"type": "string", "enum": ["in", "out"], "description": "Set `out` to zoom in and `in` to zoom out."}}}
            ]
        }
    })
}

fn annotations(
    title: &str,
    read_only: bool,
    destructive: bool,
    idempotent: bool,
    open_world: bool,
) -> Value {
    json!({
        "title": title,
        "readOnlyHint": read_only,
        "destructiveHint": destructive,
        "idempotentHint": idempotent,
        "openWorldHint": open_world
    })
}

fn snapshot_tool() -> Value {
    json!({
        "name": "snapshot",
        "title": "Snapshot Screen",
        "description": "Read the screen as text with `@eN` refs. Set `json` to true for Observation JSON.",
        "annotations": annotations("Snapshot Screen", true, false, true, false),
        "inputSchema": {
            "type": "object",
            "properties": {
                "device": { "type": "string", "description": "Device id from `devices`. Omit for the default or only device." },
                "json": { "type": "boolean", "description": "Set true for Observation JSON." }
            },
            "additionalProperties": false
        }
    })
}

fn screen_tool() -> Value {
    json!({
        "name": "screen",
        "title": "Capture or Resolve Screen",
        "description": "Capture the screen as PNG. Set `annotate` to add `#N` boxes. Set `resolve` to replace `#N` labels with coordinates from the last annotated capture. Do not set both.",
        "annotations": annotations("Capture or Resolve Screen", true, false, true, false),
        "inputSchema": {
            "type": "object",
            "properties": {
                "device": {"type": "string", "description": "Device id from `devices`. Omit for the default or only device."},
                "annotate": {"type": "boolean", "description": "Set true to add numbered `#N` boxes."},
                "resolve": {"type": "string", "description": "Text with `#N` labels to replace using the last annotated capture."}
            },
            "additionalProperties": false
        }
    })
}

fn act_tool() -> Value {
    json!({
        "name": "act",
        "title": "Run One Action",
        "description": "Run one action and return what changed. `action.kind` is `tap`, `type`, `press`, `swipe`, `drag`, `scroll`, `set` or `pinch`. Get `@eN` refs from `snapshot`. `tap` accepts `count` and `long`.",
        "annotations": annotations("Run One Action", false, true, false, false),
        "inputSchema": {
            "type": "object",
            "properties": {
                "device": {"type": "string", "description": "Device id from `devices`. Omit for the default or only device."},
                "action": {"$ref": "#/$defs/action", "description": "One action. Set `kind` and its fields."}
            },
            "required": ["action"],
            "additionalProperties": false,
            "$defs": action_defs()
        }
    })
}

fn devices_tool() -> Value {
    json!({
        "name": "devices",
        "title": "List Devices",
        "description": "List connected devices with id, model, OS, tier and lease. Pass an id in `device` when several are connected.",
        "annotations": annotations("List Devices", true, false, true, false),
        "inputSchema": {
            "type": "object",
            "properties": {},
            "additionalProperties": false
        }
    })
}

fn tools() -> Vec<Value> {
    vec![snapshot_tool(), screen_tool(), act_tool(), devices_tool()]
}

fn text_reply(text: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }] })
}

fn image_text_reply(text: impl Into<String>, png: &str) -> Value {
    json!({
        "content": [
            { "type": "text", "text": text.into() },
            { "type": "image", "data": png, "mimeType": "image/png" }
        ]
    })
}

fn error_reply(text: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }], "isError": true })
}

fn failure_text(f: &Failure) -> String {
    let mut text = f.message();
    if let Some(h) = f.hint() {
        text.push_str("\nhint: ");
        text.push_str(&h);
    }
    if let Failure::Rpc(_) = f
        && let Some(screen) = f.screen()
    {
        text.push('\n');
        text.push_str(&screen);
    }
    text
}

fn display_param(params: &mut Value) {
    let display = commands::display_mode(&std::env::var("PHONEDRIVER_DISPLAY").unwrap_or_default());
    commands::put_display(params, display);
}

fn as_object<'a>(value: &'a Value, where_: &str) -> Result<&'a Map<String, Value>, String> {
    value
        .as_object()
        .ok_or_else(|| format!("`{where_}` must be an object."))
}

fn check_keys(obj: &Map<String, Value>, allowed: &[&str], where_: &str) -> Result<(), String> {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("Unknown field `{key}` in {where_}."));
        }
    }
    Ok(())
}

fn opt_bool(obj: &Map<String, Value>, name: &str) -> Result<Option<bool>, String> {
    match obj.get(name) {
        None => Ok(None),
        Some(Value::Bool(v)) => Ok(Some(*v)),
        Some(_) => Err(format!("`{name}` must be true or false.")),
    }
}

fn str_arg(value: &Value, name: &str, allow_empty: bool) -> Result<String, String> {
    let s = value
        .as_str()
        .ok_or_else(|| format!("`{name}` must be a string."))?;
    if !allow_empty && s.is_empty() {
        return Err(format!("`{name}` must not be empty."));
    }
    Ok(s.to_string())
}

fn int_arg(value: Option<&Value>, name: &str, min: Option<i64>) -> Result<Option<i64>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    let n = if let Some(i) = value.as_i64() {
        i
    } else if let Some(f) = value.as_f64() {
        if !f.is_finite() || f.fract() != 0.0 || f < i64::MIN as f64 || f > i64::MAX as f64 {
            return Err(format!("`{name}` must be an integer."));
        }
        f as i64
    } else {
        return Err(format!("`{name}` must be an integer."));
    };
    if let Some(min) = min
        && n < min
    {
        return Err(format!("`{name}` must be at least {min}."));
    }
    Ok(Some(n))
}

fn u32_arg(value: Option<&Value>, name: &str, min: i64) -> Result<Option<u32>, String> {
    int_arg(value, name, Some(min))?
        .map(|n| u32::try_from(n).map_err(|_| format!("`{name}` must be at most {}.", u32::MAX)))
        .transpose()
}

fn valid_number(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    if s.is_empty() {
        return false;
    }
    let mut dots = 0;
    let mut digit = false;
    for c in s.chars() {
        if c.is_ascii_digit() {
            digit = true;
        } else if c == '.' && dots == 0 {
            dots += 1;
        } else {
            return false;
        }
    }
    digit && !s.starts_with('.') && !s.ends_with('.')
}

fn parse_point(s: &str, where_: &str) -> Result<(f32, f32), String> {
    let (a, b) = if s.contains(',') {
        let mut parts = s.split(',');
        let (Some(a), Some(b), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("`{where_}` must use `x,y` coordinates."));
        };
        (a.trim(), b.trim())
    } else {
        let mut parts = s.split_whitespace();
        let (Some(a), Some(b), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("`{where_}` must use `x,y` coordinates."));
        };
        (a, b)
    };
    if !valid_number(a) || !valid_number(b) {
        return Err(format!("`{where_}` must use `x,y` coordinates."));
    }
    let x = a
        .parse::<f32>()
        .map_err(|_| format!("`{where_}` must use `x,y` coordinates."))?;
    let y = b
        .parse::<f32>()
        .map_err(|_| format!("`{where_}` must use `x,y` coordinates."))?;
    if !x.is_finite() || !y.is_finite() {
        return Err(format!("`{where_}` must use `x,y` coordinates."));
    }
    Ok((x, y))
}

fn point_if_any(s: &str) -> Option<(f32, f32)> {
    parse_point(s, "target").ok()
}

fn parse_target(value: &Value, where_: &str) -> Result<Target, String> {
    let s = value
        .as_str()
        .ok_or_else(|| format!("`{where_}` must be a non-empty target string."))?;
    if s.trim().is_empty() {
        return Err(format!("`{where_}` must be a non-empty target string."));
    }
    if let Some(rest) = s.strip_prefix('@') {
        if rest.is_empty() {
            return Err(format!("`{where_}` needs text after `@`."));
        }
        let r: Ref = serde_json::from_value(json!(rest))
            .map_err(|_| format!("`{where_}` must be an `@eN` ref, for example `@e1`."))?;
        return Ok(Target::Ref { r#ref: r });
    }
    if let Some(rest) = s.strip_prefix('#') {
        if rest.is_empty() {
            return Err(format!("`{where_}` needs text after `#`."));
        }
        return Ok(Target::Id {
            id: rest.to_string(),
            text: Some(s.to_string()),
            role: None,
        });
    }
    if let Some((x, y)) = point_if_any(s) {
        return Ok(Target::Point {
            point: PointJson { x, y },
        });
    }
    Ok(Target::Text {
        text: s.to_string(),
        role: None,
    })
}

fn require_target(obj: &Map<String, Value>, name: &str, where_: &str) -> Result<Target, String> {
    let value = obj
        .get(name)
        .ok_or_else(|| format!("`{where_}` needs `{name}`."))?;
    parse_target(value, name)
}

const DAEMON_PRESS: &[&str] = &[
    "home",
    "back",
    "recents",
    "notifications",
    "lock",
    "volume-up",
    "volume-down",
    "enter",
    "hide-keyboard",
    "fingerprint",
    "wrong-fingerprint",
    "landscape",
    "portrait",
    "backspace",
    "tab",
    "escape",
    "arrow-up",
    "arrow-down",
    "arrow-left",
    "arrow-right",
];

fn is_daemon_press(key: &str) -> bool {
    let low = key.trim().to_ascii_lowercase().replace('_', "-");
    DAEMON_PRESS.contains(&low.as_str())
}

fn parse_action(value: &Value) -> Result<(Action, &'static str), String> {
    let a = as_object(value, "action")?;
    let kind = a.get("kind").and_then(Value::as_str).ok_or_else(|| {
        "`action.kind` is missing. Set it to a supported action kind.".to_string()
    })?;
    let only = |allowed: &[&str]| -> Result<(), String> {
        check_keys(a, allowed, &format!("`{kind}` action"))
    };
    match kind {
        "tap" => {
            only(&["kind", "target", "count", "long"])?;
            let target = require_target(a, "target", "tap")?;
            let count = u32_arg(a.get("count"), "count", 1)?;
            let long = u32_arg(a.get("long"), "long", 1)?;
            let action = Action::Tap {
                target,
                count,
                long,
                select: None,
            };
            if let Some(why) = action.refusal() {
                return Err(why);
            }
            Ok((action, "tap"))
        }
        "type" => {
            only(&["kind", "text", "into", "secret"])?;
            let text = a
                .get("text")
                .ok_or_else(|| "Set `text` for `type`.".to_string())?;
            let text = text
                .as_str()
                .ok_or_else(|| "`text` must be a string.".to_string())?
                .to_string();
            if text.is_empty() {
                let into = a
                    .get("into")
                    .ok_or_else(|| "Empty `text` needs `into` to clear a field.".to_string())?;
                if a.contains_key("secret") {
                    return Err("Do not set `secret` when empty `text` clears a field.".into());
                }
                let target = parse_target(into, "into")?;
                return Ok((Action::Clear { target }, "type"));
            }
            let into = match a.get("into") {
                Some(v) => Some(parse_target(v, "into")?),
                None => None,
            };
            let secret = opt_bool(a, "secret")?.unwrap_or(false);
            Ok((
                Action::Type {
                    text,
                    into,
                    mode: None,
                    secret,
                    submit: false,
                    append: false,
                },
                "type",
            ))
        }
        "press" => {
            only(&["kind", "key", "hold_ms", "delay_ms", "chord"])?;
            let raw = a
                .get("key")
                .ok_or_else(|| "Set `key` for `press`.".to_string())?;
            let keys: Vec<String> = if let Some(s) = raw.as_str() {
                vec![s.to_string()]
            } else if let Some(list) = raw.as_array() {
                if list.is_empty() {
                    return Err("`key` must be a string or a non-empty array of strings.".into());
                }
                let mut keys = Vec::with_capacity(list.len());
                for item in list {
                    let s = item.as_str().ok_or_else(|| {
                        "`key` must be a string or a non-empty array of strings.".to_string()
                    })?;
                    keys.push(s.to_string());
                }
                keys
            } else {
                return Err("`key` must be a string or a non-empty array of strings.".into());
            };
            if keys.iter().any(|k| k.trim().is_empty()) {
                return Err("Each key must be a non-empty string.".into());
            }
            let hold_ms = u32_arg(a.get("hold_ms"), "hold_ms", 1)?;
            let delay_ms = u32_arg(a.get("delay_ms"), "delay_ms", 0)?;
            let chord = opt_bool(a, "chord")?.unwrap_or(false);
            if chord && keys.len() < 2 {
                return Err("`chord` needs at least two keys.".into());
            }
            if chord && delay_ms.is_some() {
                return Err("Do not set `delay_ms` with `chord`.".into());
            }
            if keys.len() == 1 && hold_ms.is_none() && delay_ms.is_none() && !chord {
                let k = &keys[0];
                if is_daemon_press(k) {
                    let low = k.trim().to_ascii_lowercase().replace('_', "-");
                    return Ok((Action::Press { key: low }, "press"));
                }
            }
            Ok((
                Action::Keys {
                    keys,
                    hold_ms,
                    delay_ms,
                    chord,
                },
                "press",
            ))
        }
        "swipe" => {
            only(&["kind", "from", "to", "ms"])?;
            let from = a
                .get("from")
                .ok_or_else(|| "`swipe` needs `from` and `to` as `x,y` points.".to_string())?;
            let to = a
                .get("to")
                .ok_or_else(|| "`swipe` needs `from` and `to` as `x,y` points.".to_string())?;
            let (x0, y0) = parse_point(
                from.as_str()
                    .ok_or_else(|| "`from` must be an `x,y` point string.".to_string())?,
                "from",
            )?;
            let (x1, y1) = parse_point(
                to.as_str()
                    .ok_or_else(|| "`to` must be an `x,y` point string.".to_string())?,
                "to",
            )?;
            let ms = u32_arg(a.get("ms"), "ms", 1)?.unwrap_or(300);
            let n = 8u32;
            let path = (0..=n)
                .map(|i| {
                    let f = i as f32 / n as f32;
                    crate::wire::PathPoint {
                        x: x0 + (x1 - x0) * f,
                        y: y0 + (y1 - y0) * f,
                        t_ms: ms * i / n,
                    }
                })
                .collect();
            Ok((
                Action::Gesture {
                    fingers: vec![path],
                },
                "swipe",
            ))
        }
        "drag" => {
            only(&["kind", "from", "to", "ms"])?;
            let from = require_target(a, "from", "drag")?;
            let to = require_target(a, "to", "drag")?;
            let ms = u32_arg(a.get("ms"), "ms", 1)?;
            Ok((Action::Drag { from, to, ms }, "drag"))
        }
        "scroll" => {
            only(&["kind", "direction", "until"])?;
            let direction = match a.get("direction").and_then(Value::as_str) {
                Some("up") => Direction::Up,
                Some("down") => Direction::Down,
                Some("left") => Direction::Left,
                Some("right") => Direction::Right,
                _ => {
                    return Err("`direction` must be `up`, `down`, `left` or `right`.".into());
                }
            };
            let until = match a.get("until") {
                Some(v) => Some(parse_target(v, "until")?),
                None => None,
            };
            Ok((
                Action::Scroll {
                    direction,
                    within: None,
                    until,
                    max: None,
                    collect: None,
                },
                "scroll",
            ))
        }
        "set" => {
            only(&["kind", "fields"])?;
            let fields = a
                .get("fields")
                .and_then(Value::as_array)
                .filter(|f| !f.is_empty())
                .ok_or_else(|| "Set `fields` with at least one field for `set`.".to_string())?;
            let mut out = Vec::with_capacity(fields.len());
            for (i, field) in fields.iter().enumerate() {
                let f = as_object(field, "field")?;
                check_keys(
                    f,
                    &["field", "value", "secret"],
                    &format!("set field {}", i + 1),
                )?;
                if !f.contains_key("field") || !f.contains_key("value") {
                    return Err(format!("Set `field` and `value` on set field {}.", i + 1));
                }
                let target = parse_target(&f["field"], &format!("fields[{i}].field"))?;
                let value = f["value"]
                    .as_str()
                    .ok_or_else(|| format!("The `value` on set field {} must be a string.", i + 1))?
                    .to_string();
                let secret = opt_bool(f, "secret")?.unwrap_or(false);
                out.push(SetField {
                    field: target,
                    value,
                    secret,
                    rows: false,
                });
            }
            Ok((
                Action::Set {
                    fields: out,
                    persona: None,
                },
                "set",
            ))
        }
        "pinch" => {
            only(&["kind", "direction"])?;
            let direction = match a.get("direction").and_then(Value::as_str) {
                Some("in") => PinchDirection::In,
                Some("out") => PinchDirection::Out,
                _ => return Err("`direction` must be `in` or `out`.".into()),
            };
            Ok((
                Action::Pinch {
                    direction,
                    at: None,
                    distance: None,
                },
                "pinch",
            ))
        }
        _ => {
            Err("`action.kind` must be `tap`, `type`, `press`, `swipe`, `drag`, `scroll`, `set` or `pinch`.".into())
        }
    }
}

struct ToolOutcome {
    reply: Value,
    annotated: Option<PathBuf>,
}

impl ToolOutcome {
    fn text(text: impl Into<String>) -> Self {
        ToolOutcome {
            reply: text_reply(text),
            annotated: None,
        }
    }
}

struct ToolCtx {
    client: Option<Client>,
    session: String,
    default_device: Option<String>,
    cancel: watch::Receiver<bool>,
    evidence: bool,
}

impl ToolCtx {
    fn device_for(
        &self,
        args: &Value,
        required_for_device: bool,
    ) -> Result<Option<String>, String> {
        let obj = as_object(args, "arguments")?;
        let device = match obj.get("device") {
            None => self.default_device.clone(),
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            Some(_) => return Err("`device` must be a non-empty string.".into()),
        };
        let _ = required_for_device;
        Ok(device)
    }

    async fn call_result(&mut self, method: &str, params: Value) -> Result<Value, Failure> {
        if self.client.is_none() {
            if *self.cancel.borrow() {
                return Err(Failure::Local("The tool call was cancelled.".into()));
            }
            let client = Client::connect_as(self.session.clone(), "mcp").await?;
            self.client = Some(client);
        }
        let result = self
            .client
            .as_mut()
            .expect("client just connected")
            .call(method, params)
            .await;
        match result {
            Ok(value) => Ok(value),
            Err(e) => {
                if e.daemon_gone() {
                    self.client = None;
                }
                Err(e)
            }
        }
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.call_result(method, params)
            .await
            .map_err(|e| failure_text(&e))
    }

    async fn call_daemon(
        &mut self,
        method: &str,
        mut params: Value,
        device: Option<&str>,
    ) -> Result<Value, String> {
        if let Some(device) = device {
            params["device"] = json!(device);
        }
        display_param(&mut params);
        self.call(method, params).await
    }

    async fn snapshot(&mut self, args: &Value) -> Result<ToolOutcome, String> {
        let obj = as_object(args, "arguments")?;
        check_keys(obj, &["device", "json"], "snapshot")?;
        let device = self.device_for(args, false)?;
        let json = opt_bool(obj, "json")?.unwrap_or(false);
        let params = json!({ "elements": json });
        let reply = self
            .call_daemon("snapshot", params, device.as_deref())
            .await?;
        if json {
            return Ok(ToolOutcome::text(reply.to_string()));
        }
        let mut text = reply
            .get("text")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .unwrap_or("no change")
            .to_string();
        if reply.get("empty").and_then(Value::as_bool).unwrap_or(false) {
            if let Ok(shot) = self
                .call_daemon(
                    "screen",
                    json!({ "annotate": false, "debug": false }),
                    device.as_deref(),
                )
                .await
                && let Some(png) = shot.get("png").and_then(Value::as_str)
                && !png.is_empty()
            {
                return Ok(ToolOutcome {
                    reply: image_text_reply(text, png),
                    annotated: None,
                });
            }
            text.push('\n');
            text.push_str(commands::EMPTY_SCREEN);
        }
        Ok(ToolOutcome::text(text))
    }

    async fn screen(
        &mut self,
        args: &Value,
        last_annotated: Option<PathBuf>,
    ) -> Result<ToolOutcome, String> {
        let obj = as_object(args, "arguments")?;
        check_keys(obj, &["device", "annotate", "resolve"], "screen")?;
        let device = self.device_for(args, false)?;
        if let Some(value) = obj.get("resolve") {
            if obj.contains_key("annotate") {
                return Err("Do not set `annotate` with `resolve`.".into());
            }
            let text = str_arg(value, "resolve", true)?;
            let Some(path) = last_annotated else {
                return Err(
                    "No annotated screenshot exists. Call `screen` with `annotate` set to true first.".into(),
                );
            };
            return Ok(ToolOutcome::text(commands::resolve_file(&path, &text)?));
        }
        let annotate = opt_bool(obj, "annotate")?.unwrap_or(false);
        let params = json!({ "annotate": annotate, "debug": false });
        let reply = self
            .call_daemon("screen", params, device.as_deref())
            .await?;
        let data = reply.get("png").and_then(Value::as_str).unwrap_or("");
        if data.is_empty() {
            return Err("The daemon returned no image.".into());
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|e| format!("The daemon sent invalid image data: {e}."))?;
        let path = output::target(None, "screenshot.png")?;
        output::write(&path, &bytes)?;
        let mut texts = Vec::new();
        for warning in reply
            .get("warnings")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            texts.push(warning.to_string());
        }
        texts.push(format!("Screenshot written to {}", path.display()));
        let mut content = vec![json!({
            "type": "image",
            "data": data,
            "mimeType": "image/png"
        })];
        for text in texts {
            content.push(json!({ "type": "text", "text": text }));
        }
        let annotated = annotate.then_some(path);
        Ok(ToolOutcome {
            reply: json!({ "content": content }),
            annotated,
        })
    }

    async fn act(&mut self, args: &Value) -> Result<ToolOutcome, String> {
        let obj = as_object(args, "arguments")?;
        check_keys(obj, &["device", "action"], "act")?;
        let device = self.device_for(args, false)?;
        let action = obj
            .get("action")
            .ok_or_else(|| "Set `action` for `act`.".to_string())?;
        let (action, kind) = parse_action(action)?;
        let wire = serde_json::to_value(&action)
            .map_err(|e| format!("Could not encode the action: {e}."))?;
        let mut params = json!({ "action": wire });
        if self.evidence {
            params["evidence"] = json!(true);
        }
        if let Some(device) = &device {
            params["device"] = json!(device);
        }
        display_param(&mut params);
        let (reply, evidence_id) = match self.call_result("act", params).await {
            Ok(reply) => {
                let id = reply
                    .get("evidence_id")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                (reply, id)
            }
            Err(e) => {
                let id = match &e {
                    Failure::Rpc(r) => r
                        .data
                        .get("evidence_id")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    _ => None,
                };
                if let Some(id) = id {
                    let mut outcome = ToolOutcome {
                        reply: error_reply(failure_text(&e)),
                        annotated: None,
                    };
                    outcome.reply["structuredContent"] = json!({"evidence_id": id});
                    return Ok(outcome);
                }
                return Err(failure_text(&e));
            }
        };
        let done = |mut outcome: ToolOutcome| -> ToolOutcome {
            if let Some(id) = &evidence_id {
                outcome.reply["structuredContent"] = json!({"evidence_id": id});
            }
            outcome
        };
        let ok = reply.get("ok").and_then(Value::as_bool) != Some(false);
        if ok && matches!(kind, "type" | "set") {
            match self
                .call_daemon("snapshot", json!({ "diff": false }), device.as_deref())
                .await
            {
                Ok(snap) => {
                    let mut lines = action_head_lines(&reply);
                    let text = snap
                        .get("text")
                        .and_then(Value::as_str)
                        .filter(|t| !t.is_empty())
                        .unwrap_or("no change");
                    lines.push(text.to_string());
                    return Ok(done(ToolOutcome::text(lines.join("\n"))));
                }
                Err(e) => {
                    let mut lines = action_head_lines(&reply);
                    lines.push(format!("Full snapshot failed. {e}"));
                    append_action_observation(&reply, &mut lines);
                    if lines.is_empty() {
                        lines.push("done".into());
                    }
                    return Ok(done(ToolOutcome::text(lines.join("\n"))));
                }
            }
        }
        let mut lines = action_head_lines(&reply);
        let empty = reply
            .pointer("/observation/empty")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        append_action_observation(&reply, &mut lines);
        if empty {
            if let Ok(shot) = self
                .call_daemon(
                    "screen",
                    json!({ "annotate": false, "debug": false }),
                    device.as_deref(),
                )
                .await
                && let Some(png) = shot.get("png").and_then(Value::as_str)
                && !png.is_empty()
            {
                let text = if lines.is_empty() {
                    "the screen changed".to_string()
                } else {
                    lines.join("\n")
                };
                return Ok(done(ToolOutcome {
                    reply: image_text_reply(text, png),
                    annotated: None,
                }));
            }
            if !lines.iter().any(|l| l == commands::EMPTY_SCREEN) {
                lines.push(commands::EMPTY_SCREEN.to_string());
            }
        }
        if lines.is_empty() {
            lines.push("done".into());
        }
        Ok(done(ToolOutcome::text(lines.join("\n"))))
    }

    async fn devices(&mut self, args: &Value) -> Result<ToolOutcome, String> {
        let obj = as_object(args, "arguments")?;
        check_keys(obj, &[], "devices")?;
        let result = self.call("devices", json!({})).await?;
        let entries = result
            .as_array()
            .cloned()
            .or_else(|| result.get("devices").and_then(Value::as_array).cloned())
            .unwrap_or_default();
        let mut lines = Vec::new();
        for d in entries {
            let text = |key: &str| d.get(key).and_then(Value::as_str).unwrap_or("?");
            let mut parts = vec![
                d.get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("?")
                    .to_string(),
                d.get("model")
                    .and_then(Value::as_str)
                    .unwrap_or("?")
                    .to_string(),
                d.get("os")
                    .and_then(Value::as_str)
                    .unwrap_or("?")
                    .to_string(),
            ];
            if let Some(tier) = d.get("tier").and_then(Value::as_str)
                && !tier.is_empty()
            {
                parts.push(tier.to_string());
            }
            if d.get("connected").and_then(Value::as_bool) == Some(false) {
                parts.push("offline".into());
            }
            if let Some(by) = d.get("leased_by").and_then(Value::as_str)
                && !by.is_empty()
            {
                parts.push(format!("leased by {by}"));
            }
            if let Some(display) = d.get("hidden_display").and_then(Value::as_i64) {
                parts.push(format!("hidden display {display}"));
            }
            let _ = text;
            lines.push(parts.join(" · "));
        }
        if lines.is_empty() {
            lines.push("no devices connected".into());
        }
        Ok(ToolOutcome::text(lines.join("\n")))
    }
}

fn action_head_lines(reply: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(summary) = reply.get("summary").and_then(Value::as_str)
        && !summary.is_empty()
    {
        lines.push(summary.to_string());
    }
    if reply.get("verified").and_then(Value::as_bool) == Some(false) {
        let shows = reply
            .pointer("/unverified/shows")
            .and_then(Value::as_str)
            .unwrap_or("");
        let hint = reply
            .pointer("/unverified/hint")
            .and_then(Value::as_str)
            .filter(|h| !h.is_empty());
        let mut line = format!("not verified: {shows}");
        if let Some(hint) = hint {
            line.push_str(&format!(" — {hint}"));
        }
        lines.push(line);
    }
    if let Some(crashed) = reply.get("crashed")
        && !crashed.is_null()
    {
        let app = crashed.get("app").and_then(Value::as_str).unwrap_or("");
        let what = crashed.get("what").and_then(Value::as_str).unwrap_or("");
        lines.push(format!("crashed: {app} {what}"));
    }
    lines
}

fn append_action_observation(reply: &Value, lines: &mut Vec<String>) {
    if let Some(text) = reply.pointer("/observation/text").and_then(Value::as_str)
        && !text.is_empty()
    {
        lines.push(text.to_string());
    }
}

async fn run_tool(
    ctx: &mut ToolCtx,
    name: &str,
    params: &Value,
    last_annotated: Option<PathBuf>,
) -> Result<ToolOutcome, String> {
    let raw_args = params.get("arguments").cloned().unwrap_or(Value::Null);
    let args = if raw_args.is_null() {
        json!({})
    } else {
        if !raw_args.is_object() {
            return Err("`arguments` must be an object.".into());
        }
        raw_args
    };
    match name {
        "snapshot" => ctx.snapshot(&args).await,
        "screen" => ctx.screen(&args, last_annotated).await,
        "act" => ctx.act(&args).await,
        "devices" => ctx.devices(&args).await,
        other => Err(format!("Unknown tool `{other}`. Available tools: {TOOLS}.")),
    }
}

struct Completion {
    id: Value,
    outcome: Result<ToolOutcome, String>,
    client: Option<Client>,
}

struct Active {
    id: Value,
    cancel: watch::Sender<bool>,
    cancelled: bool,
}

struct Pending {
    id: Value,
    params: Value,
}

struct Server {
    device: Option<String>,
    evidence: bool,
    session: String,
    client: Option<Client>,
    last_annotated: Option<PathBuf>,
    active: Option<Active>,
    queue: VecDeque<Pending>,
}

impl Server {
    fn new(device: Option<String>, evidence: bool) -> Self {
        Server {
            device,
            evidence,
            session: format!("mcp-{}", std::process::id()),
            client: None,
            last_annotated: None,
            active: None,
            queue: VecDeque::new(),
        }
    }

    fn start_call(&mut self, id: Value, params: Value, done: mpsc::UnboundedSender<Completion>) {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let client = self.client.take();
        let session = self.session.clone();
        let default_device = self.device.clone();
        let evidence = self.evidence;
        let last_annotated = self.last_annotated.clone();
        let (cancel_tx, cancel_rx) = watch::channel(false);
        self.active = Some(Active {
            id: id.clone(),
            cancel: cancel_tx,
            cancelled: false,
        });
        tokio::spawn(async move {
            let mut ctx = ToolCtx {
                client,
                session,
                default_device,
                cancel: cancel_rx.clone(),
                evidence,
            };
            let (doing_tx, _doing_rx) = watch::channel(String::new());
            let cancel_scope = cancel_rx.clone();
            let outcome = CANCEL
                .scope(
                    cancel_scope,
                    DOING.scope(doing_tx, async {
                        if *cancel_rx.borrow() {
                            return Err("The tool call was cancelled.".to_string());
                        }
                        run_tool(&mut ctx, &name, &params, last_annotated).await
                    }),
                )
                .await;
            let client = ctx.client;
            let _ = done.send(Completion {
                id,
                outcome,
                client,
            });
        });
    }

    fn cancel(&mut self, request_id: &Value) {
        if let Some(active) = &mut self.active
            && &active.id == request_id
        {
            active.cancelled = true;
            let _ = active.cancel.send(true);
            return;
        }
        self.queue.retain(|p| &p.id != request_id);
    }
}

async fn write_json(stdout: &mut tokio::io::Stdout, value: &Value) -> Result<(), String> {
    let mut text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    text.push('\n');
    stdout
        .write_all(text.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    stdout.flush().await.map_err(|e| e.to_string())?;
    Ok(())
}

async fn serve(device: Option<String>, evidence: bool) -> Result<(), String> {
    let (in_tx, mut in_rx) = mpsc::unbounded_channel::<Option<String>>();
    tokio::spawn(async move {
        let mut lines = BufReader::new(tokio::io::stdin()).lines();
        loop {
            match lines.next_line().await {
                Ok(Some(line)) => {
                    if in_tx.send(Some(line)).is_err() {
                        break;
                    }
                }
                _ => {
                    let _ = in_tx.send(None);
                    break;
                }
            }
        }
    });
    let (done_tx, mut done_rx) = mpsc::unbounded_channel::<Completion>();
    let mut server = Server::new(device, evidence);
    let mut stdout = tokio::io::stdout();
    loop {
        tokio::select! {
            incoming = in_rx.recv() => {
                let Some(Some(line)) = incoming else { break };
                if line.trim().is_empty() { continue; }
                let request = match serde_json::from_str::<Value>(&line) {
                    Ok(request) => request,
                    Err(_) => {
                        let reply = json!({
                            "jsonrpc": "2.0",
                            "id": Value::Null,
                            "error": { "code": -32700, "message": "Parse error." }
                        });
                        write_json(&mut stdout, &reply).await?;
                        continue;
                    }
                };
                if !request.is_object() {
                    let reply = json!({
                        "jsonrpc": "2.0",
                        "id": Value::Null,
                        "error": { "code": -32600, "message": "Invalid request." }
                    });
                    write_json(&mut stdout, &reply).await?;
                    continue;
                }
                let method = match request.get("method").and_then(Value::as_str) {
                    Some(method) => method.to_string(),
                    None => {
                        let reply = json!({
                            "jsonrpc": "2.0",
                            "id": Value::Null,
                            "error": { "code": -32600, "message": "Invalid request." }
                        });
                        write_json(&mut stdout, &reply).await?;
                        continue;
                    }
                };
                let method = method.as_str();
                let id = request.get("id").cloned();
                let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
                if method == "notifications/cancelled" {
                    if let Some(request_id) = params.get("requestId") {
                        server.cancel(request_id);
                    }
                    continue;
                }
                let Some(id) = id else { continue };
                match method {
                    "initialize" => {
                        let version = params
                            .get("protocolVersion")
                            .and_then(Value::as_str)
                            .unwrap_or("2025-06-18");
                        let reply = json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": {
                                "protocolVersion": version,
                                "capabilities": { "tools": {} },
                                "serverInfo": {
                                    "name": "phonedriver",
                                    "title": "phonedriver",
                                    "version": env!("CARGO_PKG_VERSION")
                                },
                                "instructions": INSTRUCTIONS
                            }
                        });
                        write_json(&mut stdout, &reply).await?;
                    }
                    "ping" => {
                        write_json(&mut stdout, &json!({"jsonrpc":"2.0","id":id,"result":{}})).await?;
                    }
                    "tools/list" => {
                        write_json(&mut stdout, &json!({"jsonrpc":"2.0","id":id,"result":{"tools":tools()}})).await?;
                    }
                    "tools/call" => {
                        if server.active.is_some() {
                            server.queue.push_back(Pending { id, params });
                        } else {
                            server.start_call(id, params, done_tx.clone());
                        }
                    }
                    other => {
                        write_json(&mut stdout, &json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": {"code": -32601, "message": format!("Unknown method `{other}`.")}
                        })).await?;
                    }
                }
            },
            done = done_rx.recv(), if server.active.is_some() => {
                let Some(completion) = done else { continue };
                let active = server.active.take();
                let cancelled = active.as_ref().is_some_and(|a| a.cancelled);
                server.client = completion.client;
                if let Ok(outcome) = &completion.outcome
                    && let Some(path) = &outcome.annotated
                {
                    server.last_annotated = Some(path.clone());
                }
                if !cancelled {
                    let result = match completion.outcome {
                        Ok(outcome) => outcome.reply,
                        Err(e) => error_reply(e),
                    };
                    let reply = json!({"jsonrpc": "2.0", "id": completion.id, "result": result});
                    write_json(&mut stdout, &reply).await?;
                }
                if let Some(next) = server.queue.pop_front() {
                    server.start_call(next.id, next.params, done_tx.clone());
                }
            }
        }
    }
    Ok(())
}

pub fn run(device: Option<String>, evidence: bool) -> ExitCode {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        eprintln!("error: cannot start the async runtime");
        return ExitCode::from(1);
    };
    match rt.block_on(serve(device, evidence)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: cannot run the MCP server: {e}");
            ExitCode::from(1)
        }
    }
}
