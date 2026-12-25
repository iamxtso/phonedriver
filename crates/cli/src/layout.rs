//! Turns the Android agent's tree into `android layout`'s JSON shape.

use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};
use serde_json::{Value, json};

pub struct Options {
    pub flat: bool,
    pub full: bool,
}

#[derive(Clone)]
pub struct Json(JsonKind);

#[derive(Clone)]
enum JsonKind {
    Value(Value),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn value(v: Value) -> Json {
        Json(JsonKind::Value(v))
    }

    fn array(items: Vec<Json>) -> Json {
        Json(JsonKind::Array(items))
    }

    fn object() -> Json {
        Json(JsonKind::Object(Vec::new()))
    }

    fn set(&mut self, key: &str, value: Json) {
        if let JsonKind::Object(fields) = &mut self.0 {
            fields.push((key.to_string(), value));
        }
    }
}

impl Serialize for Json {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match &self.0 {
            JsonKind::Value(v) => v.serialize(serializer),
            JsonKind::Array(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            JsonKind::Object(fields) => {
                let mut map = serializer.serialize_map(Some(fields.len()))?;
                for (key, value) in fields {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

fn rect_text(b: &[i64]) -> String {
    format!("[{},{}][{},{}]", b[0], b[1], b[2], b[3])
}

fn s<'a>(n: &'a Value, key: &str) -> Option<&'a str> {
    n.get(key)
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty())
}

fn bounds(n: &Value) -> Option<[i64; 4]> {
    let b = n.get("b")?.as_array()?;
    if b.len() != 4 {
        return None;
    }
    let mut out = [0i64; 4];
    for (i, v) in b.iter().enumerate() {
        out[i] = v.as_i64()?;
    }
    Some(out)
}

struct Tree<'a> {
    nodes: &'a [Value],
    kids: Vec<Vec<usize>>,
}

impl<'a> Tree<'a> {
    fn of(raw: &'a Value) -> Result<Tree<'a>, String> {
        let nodes = raw
            .get("nodes")
            .and_then(Value::as_array)
            .ok_or("the agent's tree has no nodes")?;
        let mut kids = vec![Vec::new(); nodes.len()];
        for (i, n) in nodes.iter().enumerate() {
            let p = n.get("p").and_then(Value::as_i64).unwrap_or(-1);
            if p >= 0 && (p as usize) < nodes.len() {
                kids[p as usize].push(i);
            }
        }
        Ok(Tree { nodes, kids })
    }

    fn roots(&self, window: i64) -> Vec<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                n.get("p").and_then(Value::as_i64).unwrap_or(-1) == -1
                    && n.get("w").and_then(Value::as_i64) == Some(window)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// The node's own JSON object, its kept children, and whether it is kept at all.
    fn node(&self, i: usize, opts: &Options) -> Result<(Json, Vec<Json>, bool), String> {
        let n = &self.nodes[i];
        let flags: &str = n.get("f").and_then(Value::as_str).unwrap_or("");
        let actions: Vec<&str> = n
            .get("a")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let b = bounds(n);
        let hidden = !flags.contains('V');
        let (w, h) = b.map_or((0, 0), |r| (r[2] - r[0], r[3] - r[1]));

        let mut interactions = Vec::new();
        if flags.contains('P') {
            interactions.push("PASSWORD");
        }
        if flags.contains('S') {
            interactions.push("SCROLLABLE");
        }
        if flags.contains('c') {
            interactions.push("CHECKABLE");
        }
        if flags.contains('k') || actions.contains(&"tap") {
            interactions.push("CLICKABLE");
        }
        if flags.contains('l') || actions.contains(&"long_tap") {
            interactions.push("LONG_CLICKABLE");
        }
        if flags.contains('f') {
            interactions.push("FOCUSABLE");
        }
        if flags.contains('E') {
            interactions.push("EDITABLE");
        }
        let mut state = Vec::new();
        if flags.contains('C') {
            state.push("CHECKED");
        }
        if flags.contains('s') {
            state.push("SELECTED");
        }
        if flags.contains('F') {
            state.push("FOCUSED");
        }

        let mut children = Vec::new();
        for &k in &self.kids[i] {
            let (value, kept_kids, kept) = self.node(k, opts)?;
            if opts.flat {
                if kept {
                    children.push(value);
                }
                children.extend(kept_kids);
            } else if kept {
                children.push(value);
            } else {
                children.extend(kept_kids);
            }
        }

        let has_text = s(n, "text").is_some() || s(n, "desc").is_some();
        let has_interaction = !interactions.is_empty();
        let kept = if opts.full {
            true
        } else {
            !hidden && w > 0 && h > 0 && (has_text || has_interaction || !state.is_empty())
        };

        let mut o = Json::object();
        o.set("class", Json::value(json!(s(n, "cls").unwrap_or(""))));
        if let Some(id) = s(n, "id") {
            o.set("resource-id", Json::value(json!(id)));
        }
        if let Some(t) = s(n, "text") {
            o.set("text", Json::value(json!(t)));
        }
        if let Some(d) = s(n, "desc") {
            o.set("content-desc", Json::value(json!(d)));
        }
        if !interactions.is_empty() {
            o.set("interactions", Json::value(json!(interactions)));
        }
        if !state.is_empty() {
            o.set("state", Json::value(json!(state)));
        }
        if !flags.contains('e') {
            o.set("disabled", Json::value(json!(true)));
        }
        if opts.full && (w == 0 || h == 0) {
            o.set("off-screen", Json::value(json!(true)));
        }
        if opts.full && hidden {
            o.set("hidden", Json::value(json!(true)));
        }
        if let Some(r) = b
            && !hidden
            && w > 0
            && h > 0
        {
            o.set("bounds", Json::value(json!(rect_text(&r))));
            o.set(
                "center",
                Json::value(json!(format!(
                    "[{},{}]",
                    (r[0] + r[2]).div_euclid(2),
                    (r[1] + r[3]).div_euclid(2)
                ))),
            );
        }
        if !opts.flat && !children.is_empty() {
            o.set("children", Json::array(children.clone()));
        }
        Ok((o, children, kept))
    }
}

fn window_type(kind: &str) -> String {
    match kind {
        "application" => "APPLICATION".into(),
        "system" => "SYSTEM".into(),
        "input_method" => "INPUT_METHOD".into(),
        "accessibility_overlay" => "ACCESSIBILITY_OVERLAY".into(),
        "split_screen_divider" => "SPLIT_SCREEN_DIVIDER".into(),
        other => other.to_uppercase(),
    }
}

/// `raw` is the agent's `tree` reply. Windows come out in the agent's order, each with its nodes under `content`.
pub fn convert(raw: &Value, opts: &Options) -> Result<Json, String> {
    let windows = raw
        .get("windows")
        .and_then(Value::as_array)
        .ok_or("the agent's tree has no windows")?;
    let tree = Tree::of(raw)?;
    let mut out = Vec::new();
    for w in windows {
        let id = w.get("id").and_then(Value::as_i64).unwrap_or(0);
        let mut content = Vec::new();
        for &r in &tree.roots(id) {
            let (value, kept_kids, kept) = tree.node(r, opts)?;
            if opts.flat {
                if kept {
                    content.push(value);
                }
                content.extend(kept_kids);
            } else if kept {
                content.push(value);
            } else {
                content.extend(kept_kids);
            }
        }
        let mut o = Json::object();
        o.set(
            "window-title",
            Json::value(json!(s(w, "title").unwrap_or(""))),
        );
        if let Some(package) = s(w, "package") {
            o.set("package", Json::value(json!(package)));
        }
        o.set(
            "type",
            Json::value(json!(window_type(
                w.get("type").and_then(Value::as_str).unwrap_or("")
            ))),
        );
        if w.get("active").and_then(Value::as_bool) == Some(true) {
            o.set("active", Json::value(json!(true)));
        }
        if w.get("focused").and_then(Value::as_bool) == Some(true) {
            o.set("focused", Json::value(json!(true)));
        }
        o.set(
            "layer",
            Json::value(json!(w.get("layer").and_then(Value::as_i64).unwrap_or(0))),
        );
        if let Some(b) = w.get("bounds").and_then(Value::as_array) {
            let v: Vec<i64> = b.iter().filter_map(Value::as_i64).collect();
            if v.len() == 4 {
                o.set("bounds", Json::value(json!(rect_text(&v))));
            }
        }
        o.set("content", Json::array(content));
        out.push(o);
    }
    Ok(Json::array(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_nodes_drop_from_the_default_tree_and_stay_in_the_full_one() {
        let raw = json!({
            "windows": [
                {"id": 1, "type": "application", "package": "com.example", "title": "Main", "active": true, "focused": true, "layer": 0, "bounds": [0, 0, 100, 100]},
                {"id": 2, "type": "system", "layer": 1, "bounds": [0, 0, 100, 10]}
            ],
            "nodes": [
                {"p": -1, "w": 1, "cls": "android.widget.FrameLayout", "f": "vVe", "b": [0, 0, 100, 100]},
                {"p": 0, "w": 1, "cls": "android.widget.Button", "text": "OK", "f": "vVekf", "a": ["tap"], "b": [10, 10, 50, 40]},
                {"p": 0, "w": 1, "cls": "android.widget.TextView", "text": "gone", "f": "e", "b": [0, 0, 0, 0]}
            ]
        });
        let default = serde_json::to_value(
            convert(
                &raw,
                &Options {
                    flat: false,
                    full: false,
                },
            )
            .unwrap(),
        )
        .unwrap();
        let nodes = default[0]["content"].as_array().unwrap();
        assert_eq!(nodes.len(), 1, "{default}");
        assert_eq!(nodes[0]["text"], "OK");
        assert_eq!(nodes[0]["interactions"], json!(["CLICKABLE", "FOCUSABLE"]));
        let full = serde_json::to_value(
            convert(
                &raw,
                &Options {
                    flat: false,
                    full: true,
                },
            )
            .unwrap(),
        )
        .unwrap();
        let all = full[0]["content"].as_array().unwrap()[0]["children"]
            .as_array()
            .unwrap();
        assert_eq!(all.len(), 2, "{full}");
        assert_eq!(all[1]["hidden"], true);
        assert_eq!(all[1]["off-screen"], true);
        assert!(all[1].get("bounds").is_none());
        assert_eq!(full[1]["type"], "SYSTEM");
    }
}
