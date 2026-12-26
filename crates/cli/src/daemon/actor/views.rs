use super::*;

impl Actor {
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
        let info = self.device()?.info().clone();
        let screen = info.screen;
        let dp = info.dp();
        let mut png = image.bytes;
        let mut debug = Vec::new();
        if p.annotate {
            let tuning = crate::screen::Params::from_json(&Value::Object(p.tuning.clone()));
            let annotated = crate::screen::annotate(&png, &tuning, screen, dp, p.debug)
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
