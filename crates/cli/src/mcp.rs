//! The MCP server on stdio: `snapshot`, `layout` and `screen`, all answered by the daemon.

use std::path::Path;
use std::process::ExitCode;

use base64::Engine;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::client::{Client, Failure};
use crate::commands;
use crate::output;

const TOOLS: &str = "snapshot, layout, screen";

fn snapshot_tool() -> Value {
    json!({
        "name": "snapshot",
        "description": "Prints what is on screen as compact text with @eN refs that tap and type targets accept. The header names the device, app, keyboard, settle state and alerts; indented lines name each element. Use this to read a screen; use layout only when machine JSON is needed.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "device": { "type": "string", "description": "The device id, such as android:emulator-5554 or sim:<udid>" },
                "diff": { "type": "boolean", "description": "Print only what changed since the last observation" },
                "interactive": { "type": "boolean", "description": "Print only the elements that can be tapped, typed into or scrolled" },
                "within": { "type": "string", "description": "Print only this element's subtree, its own text uncut: @ref" },
                "max_lines": { "type": "integer", "description": "Cut the output to this many lines" }
            }
        }
    })
}

fn layout_tool() -> Value {
    json!({
        "name": "layout",
        "description": "Returns the layout tree of the screen as JSON in the Android CLI's shape. Each window lists its elements with class, resource-id, text, content-desc, interactions, state, bounds, center and children. `flat` returns a flat list and `full` includes non-interactive and hidden elements. Use snapshot for compact text with refs.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "device": { "type": "string", "description": "The device id, such as android:emulator-5554 or sim:<udid>" },
                "flat": { "type": "boolean", "description": "Return a flat list instead of a tree" },
                "full": { "type": "boolean", "description": "Return the full tree, including non-interactive and hidden elements" }
            }
        }
    })
}

fn screen_tool() -> Value {
    json!({
        "name": "screen",
        "description": "Captures and inspects the screen. `capture` saves a PNG of the screen; with `annotate` it numbers UI elements as #N on the picture and in its metadata. `resolve` substitutes #N labels in a string with the center coordinates `x y` read from an annotated screenshot.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "device": { "type": "string", "description": "The device id, such as android:emulator-5554 or sim:<udid>" },
                "command": { "type": "string", "enum": ["capture", "resolve"], "description": "capture (default) or resolve" },
                "annotate": { "type": "boolean", "description": "With capture: label UI elements with numbered bounding boxes (#0, #1, ...)" },
                "output": { "type": "string", "description": "With capture: file or directory to write the PNG to (default screenshot.png in the current directory)" },
                "edge_thresh_weak": { "type": "number", "description": "With annotate: weak edge threshold 0..1 (default 0.05)" },
                "edge_thresh_strong": { "type": "number", "description": "With annotate: strong edge threshold 0..1 (default 0.1)" },
                "min_area": { "type": "number", "description": "With annotate: minimum shape area in dp2 (default 10.0)" },
                "min_rect": { "type": "number", "description": "With annotate: minimum rectangularity (default 0.2)" },
                "min_round": { "type": "number", "description": "With annotate: minimum roundness (default 0.2)" },
                "min_nested_area": { "type": "number", "description": "With annotate: minimum parent feature area in dp2 (default 1000.0)" },
                "distance": { "type": "string", "enum": ["MIN_EUCLIDEAN", "MIN_ANISOTROPIC"], "description": "With annotate: distance metric (default MIN_EUCLIDEAN)" },
                "features": { "type": "string", "enum": ["GREEDY", "FH"], "description": "With annotate: grouping algorithm (default FH)" },
                "threshold": { "type": "number", "description": "With annotate: grouping threshold (default 15)" },
                "debug": { "type": "boolean", "description": "With capture and annotate: write intermediate detection images under debug/ beside the output (default false)" },
                "screenshot": { "type": "string", "description": "With resolve: a screenshot captured with annotate" },
                "string": { "type": "string", "description": "With resolve: the string to substitute coordinates into" }
            }
        }
    })
}

fn text_reply(text: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }] })
}

fn error_reply(text: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }], "isError": true })
}

fn failure_text(f: Failure) -> String {
    match f.hint() {
        Some(h) => format!("{}\nhint: {h}", f.message()),
        None => f.message(),
    }
}

fn display_param(params: &mut Value) {
    let display = commands::display_mode(&std::env::var("PHONEDRIVER_DISPLAY").unwrap_or_default());
    commands::put_display(params, display);
}

struct Server {
    device: Option<String>,
    session: String,
    client: Option<Client>,
}

impl Server {
    async fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        if self.client.is_none() {
            let client = Client::connect_as(self.session.clone(), "mcp")
                .await
                .map_err(failure_text)?;
            self.client = Some(client);
        }
        let result = self
            .client
            .as_mut()
            .ok_or_else(|| "the daemon connection is not open".to_string())?
            .call(method, params)
            .await;
        match result {
            Ok(value) => Ok(value),
            Err(e) => {
                if e.daemon_gone() {
                    self.client = None;
                }
                Err(failure_text(e))
            }
        }
    }

    fn device_from(&self, args: &Value) -> Option<String> {
        args.get("device")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| self.device.clone())
    }

    async fn snapshot(&mut self, args: &Value) -> Value {
        let mut params = json!({
            "diff": args.get("diff").and_then(Value::as_bool).unwrap_or(false),
            "interactive": args.get("interactive").and_then(Value::as_bool).unwrap_or(false),
        });
        if let Some(max) = args.get("max_lines").and_then(Value::as_u64) {
            params["max_lines"] = json!(max);
        }
        if let Some(w) = args.get("within").and_then(Value::as_str) {
            params["within"] = json!(w.trim_start_matches('@'));
        }
        if let Some(device) = self.device_from(args) {
            params["device"] = json!(device);
        }
        display_param(&mut params);
        match self.call("snapshot", params).await {
            Ok(reply) => {
                let mut text = reply
                    .get("text")
                    .and_then(Value::as_str)
                    .filter(|t| !t.is_empty())
                    .unwrap_or("no change")
                    .to_string();
                if reply.get("empty").and_then(Value::as_bool).unwrap_or(false) {
                    text.push('\n');
                    text.push_str(commands::EMPTY_SCREEN);
                }
                text_reply(text)
            }
            Err(e) => error_reply(e),
        }
    }

    async fn layout(&mut self, args: &Value) -> Value {
        let mut params = json!({
            "flat": args.get("flat").and_then(Value::as_bool).unwrap_or(false),
            "full": args.get("full").and_then(Value::as_bool).unwrap_or(false),
        });
        if let Some(device) = self.device_from(args) {
            params["device"] = json!(device);
        }
        display_param(&mut params);
        match self.call("layout", params).await {
            Ok(reply) => {
                let text = reply.get("json").and_then(Value::as_str).unwrap_or("[]");
                text_reply(text)
            }
            Err(e) => error_reply(e),
        }
    }

    async fn screen(&mut self, args: &Value) -> Value {
        let command = args
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or_else(|| {
                if args.get("screenshot").is_some() || args.get("string").is_some() {
                    "resolve"
                } else {
                    "capture"
                }
            });
        match command {
            "capture" => self.capture(args).await,
            "resolve" => {
                let screenshot = args.get("screenshot").and_then(Value::as_str).unwrap_or("");
                let string = args.get("string").and_then(Value::as_str).unwrap_or("");
                if screenshot.is_empty() {
                    return error_reply("resolve needs `screenshot` and `string`");
                }
                match commands::resolve_file(Path::new(screenshot), string) {
                    Ok(text) => text_reply(text),
                    Err(e) => error_reply(e),
                }
            }
            other => error_reply(format!(
                "unknown command `{other}`: use `capture` or `resolve`"
            )),
        }
    }

    async fn capture(&mut self, args: &Value) -> Value {
        let mut params = json!({
            "annotate": args.get("annotate").and_then(Value::as_bool).unwrap_or(false),
            "debug": args.get("debug").and_then(Value::as_bool).unwrap_or(false),
        });
        if let Some(device) = self.device_from(args) {
            params["device"] = json!(device);
        }
        display_param(&mut params);
        for key in [
            "edge_thresh_weak",
            "edge_thresh_strong",
            "min_area",
            "min_rect",
            "min_round",
            "min_nested_area",
            "distance",
            "features",
            "threshold",
        ] {
            if let Some(value) = args.get(key) {
                params[key] = value.clone();
            }
        }
        let reply = match self.call("screen", params).await {
            Ok(reply) => reply,
            Err(e) => return error_reply(e),
        };
        let data = reply.get("png").and_then(Value::as_str).unwrap_or("");
        let bytes = match base64::engine::general_purpose::STANDARD.decode(data) {
            Ok(bytes) => bytes,
            Err(e) => return error_reply(format!("the daemon sent bad image data: {e}")),
        };
        let output = args.get("output").and_then(Value::as_str).map(Path::new);
        let path = match output::target(output, "screenshot.png") {
            Ok(path) => path,
            Err(e) => return error_reply(e),
        };
        let debug_dir = path.parent().map(|p| p.join("debug"));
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
        for file in reply
            .get("debug")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let name = file.get("name").and_then(Value::as_str).unwrap_or("");
            let description = file
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let data = file.get("png").and_then(Value::as_str).unwrap_or("");
            let bytes = match base64::engine::general_purpose::STANDARD.decode(data) {
                Ok(bytes) => bytes,
                Err(e) => return error_reply(format!("the daemon sent bad debug image data: {e}")),
            };
            let debug_path = match &debug_dir {
                Some(dir) => dir.join(name),
                None => return error_reply("the output path has no parent directory"),
            };
            if let Err(e) = output::write(&debug_path, &bytes) {
                return error_reply(e);
            }
            texts.push(format!("{description} written to {}", debug_path.display()));
        }
        if let Err(e) = output::write(&path, &bytes) {
            return error_reply(e);
        }
        texts.push(format!("Screenshot written to {}", path.display()));
        let mut content = vec![json!({ "type": "image", "data": data, "mimeType": "image/png" })];
        for text in texts {
            content.push(json!({ "type": "text", "text": text }));
        }
        json!({ "content": content })
    }

    async fn call_tool(&mut self, params: &Value) -> Value {
        let name = params.get("name").and_then(Value::as_str).unwrap_or("");
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        match name {
            "snapshot" => self.snapshot(&args).await,
            "layout" => self.layout(&args).await,
            "screen" => self.screen(&args).await,
            other => error_reply(format!("unknown tool `{other}`: this server has {TOOLS}")),
        }
    }
}

async fn handle(server: &mut Server, request: &Value) -> Option<Value> {
    let id = request.get("id")?.clone();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    let result = match method {
        "initialize" => {
            let version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("2025-06-18");
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "phonedriver", "version": env!("CARGO_PKG_VERSION") }
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": [snapshot_tool(), layout_tool(), screen_tool()] }),
        "tools/call" => server.call_tool(&params).await,
        other => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("unknown method `{other}`") }
            }));
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

async fn serve(device: Option<String>) -> Result<(), String> {
    let mut server = Server {
        device,
        session: format!("mcp-{}", std::process::id()),
        client: None,
    };
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut stdout = tokio::io::stdout();
    while let Some(line) = lines.next_line().await.map_err(|e| e.to_string())? {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(reply) = handle(&mut server, &request).await {
            let mut text = serde_json::to_string(&reply).map_err(|e| e.to_string())?;
            text.push('\n');
            stdout
                .write_all(text.as_bytes())
                .await
                .map_err(|e| e.to_string())?;
            stdout.flush().await.map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn run(device: Option<String>) -> ExitCode {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        eprintln!("error: cannot start the async runtime");
        return ExitCode::from(1);
    };
    match rt.block_on(serve(device)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: cannot run the MCP server: {e}");
            ExitCode::from(1)
        }
    }
}
