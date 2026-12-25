use super::*;

const LAYOUT_IDLE_MS: u64 = 5000;

fn with_windows(mut raw: Value, screen: Size) -> Value {
    if raw.get("windows").and_then(Value::as_array).is_some() {
        return raw;
    }
    let Some(nodes) = raw.get_mut("nodes").and_then(Value::as_array_mut) else {
        return raw;
    };
    let bounds = nodes
        .first()
        .and_then(|n| n.get("b"))
        .filter(|b| b.as_array().is_some_and(|a| a.len() == 4))
        .cloned()
        .unwrap_or_else(|| json!([0, 0, screen.w, screen.h]));
    for node in nodes {
        if let Some(obj) = node.as_object_mut() {
            obj.entry("w").or_insert_with(|| json!(0));
        }
    }
    let mut window = json!({
        "id": 0,
        "type": "application",
        "layer": 0,
        "bounds": bounds,
    });
    if let Some(package) = raw.pointer("/app/bundle_id").and_then(Value::as_str) {
        window["package"] = json!(package);
    }
    if let Some(obj) = raw.as_object_mut() {
        obj.insert("windows".into(), json!([window]));
    }
    raw
}

impl Actor {
    pub(super) async fn layout(&mut self, p: LayoutParams) -> Result<Value, Error> {
        let idle_ms = if p.no_idle { 0 } else { LAYOUT_IDLE_MS };
        let device = self.device()?;
        let screen = device.info().screen;
        let raw = device.capture_tree_waited(idle_ms).await?;
        let Some(text) = raw else {
            return Err(Error::Unsupported {
                op: Op::Tree,
                reason: "this device cannot read its layout tree",
            });
        };
        let value: Value = serde_json::from_str(&text).map_err(|e| Error::Refused {
            detail: format!("the agent sent bad tree JSON: {e}"),
        })?;
        let value = with_windows(value, screen);
        let out = crate::layout::convert(
            &value,
            &crate::layout::Options {
                flat: p.flat,
                full: p.full,
            },
        )
        .map_err(|detail| Error::Refused { detail })?;
        let json = serde_json::to_string(&out).map_err(|e| Error::Refused {
            detail: e.to_string(),
        })?;
        Ok(json!({ "json": json }))
    }

    pub(super) async fn screen(&mut self, p: ScreenParams) -> Result<Value, Error> {
        self.need(
            Capabilities::SCREENSHOT,
            Op::Screenshot,
            "this device has no screen capture",
        )?;
        let device = self.device()?;
        let shot = device.screenshot(Quality(100)).await;
        drop(device);
        let image = match shot {
            Err(Error::DeviceGone { .. }) => {
                let display = self.live.as_ref().map(|l| l.display);
                self.live = None;
                self.ensure_live(display.unwrap_or(DisplayMode::Main))
                    .await?;
                self.device()?.screenshot(Quality(100)).await?
            }
            shot => shot?,
        };
        let screen_w = self.device()?.info().screen.w;
        let mut png = image.bytes;
        let mut debug = Vec::new();
        if p.annotate {
            let density_dpi = 160.0 * (f64::from(image.width) / f64::from(screen_w));
            let tuning = crate::screen::Params::from_json(&Value::Object(p.tuning.clone()));
            let annotated = crate::screen::annotate(&png, &tuning, density_dpi, p.debug)
                .map_err(|detail| Error::Refused { detail })?;
            png = annotated.png;
            debug = annotated
                .debug
                .into_iter()
                .map(|file| {
                    json!({
                        "name": file.name,
                        "description": file.description,
                        "png": base64::engine::general_purpose::STANDARD.encode(&file.png),
                    })
                })
                .collect();
        }
        Ok(json!({
            "png": base64::engine::general_purpose::STANDARD.encode(&png),
            "width": image.width,
            "height": image.height,
            "debug": debug,
            "warnings": Vec::<String>::new(),
        }))
    }
}

impl Actor {
    pub(super) async fn screen_now(&mut self, s: &mut Session) -> Result<Rendered, Error> {
        self.fresh(s).await
    }
}
