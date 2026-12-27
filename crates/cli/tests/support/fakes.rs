#![allow(dead_code)]

use std::sync::Arc;

use async_trait::async_trait;
use phonedriver::daemon::{DeviceSource, Listed};
use phonedriver_core::device::{
    App, AppId, Button, Capabilities, ClipboardOp, Device, DeviceApps, DeviceCore,
    DeviceEnvironment, DeviceEvent, DeviceFiles, DeviceInfo, DeviceInput, DeviceObserve,
    DeviceScreen, FrameRef, Gesture, Image, ImageFormat, Key, Quality, TextInput, Url,
};
use phonedriver_core::error::Error;
use phonedriver_core::raw::RawTree;
use phonedriver_core::testing::FakeDevice;

pub const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x38, 0x71, 0xe2, 0x04,
    0x00, 0x04, 0xb4, 0x02, 0x59, 0x16, 0x2e, 0x81, 0x40, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

pub fn tree(labels: &[&str]) -> RawTree {
    let mut nodes = vec![
        r#"{"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,800],"f":"vVe"}"#
            .to_string(),
    ];
    for (i, l) in labels.iter().enumerate() {
        let top = 100 + 100 * i as i32;
        nodes.push(format!(
            r#"{{"p":0,"w":1,"cls":"android.widget.Button","text":"{l}","b":[0,{top},360,{}],"f":"vVe","a":["tap"]}}"#,
            top + 60
        ));
    }
    let json = format!(
        r#"{{"windows":[{{"id":1,"type":"application","package":"com.example","bounds":[0,0,360,800]}}],"nodes":[{}]}}"#,
        nodes.join(",")
    );
    RawTree::from_android_json(&json, 1.0).unwrap()
}

pub fn field_tree(value: &str, password: bool) -> RawTree {
    let flags = if password { "vVeEFP" } else { "vVeEF" };
    let json = format!(
        r#"{{"windows":[{{"id":1,"type":"application","package":"com.example","bounds":[0,0,360,800]}}],"nodes":[
        {{"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,800],"f":"vVe"}},
        {{"p":0,"w":1,"cls":"android.widget.EditText","text":"{value}","desc":"Field","b":[0,100,360,160],"f":"{flags}","a":["tap","set_text"]}}]}}"#
    );
    RawTree::from_android_json(&json, 1.0).unwrap()
}

pub struct Pixels(pub Arc<FakeDevice>, pub DeviceInfo);

#[async_trait]
impl DeviceCore for Pixels {
    fn info(&self) -> &DeviceInfo {
        &self.1
    }
    fn events(&self) -> tokio::sync::broadcast::Receiver<DeviceEvent> {
        self.0.events()
    }
}

#[async_trait]
impl DeviceScreen for Pixels {
    async fn hit(
        &self,
        at: phonedriver_core::geometry::Point,
    ) -> Result<Option<phonedriver_core::geometry::Rect>, Error> {
        self.0.hit(at).await
    }
    async fn tree(&self) -> Result<RawTree, Error> {
        self.0.tree().await
    }
    fn frames(&self) -> Option<tokio::sync::watch::Receiver<FrameRef>> {
        self.0.frames()
    }
    fn frames_after(&self, seq: u64) -> Vec<FrameRef> {
        self.0.frames_after(seq)
    }
    fn latest_frame(&self) -> Option<phonedriver_core::frame::CapturedFrame> {
        self.0.latest_frame()
    }
    async fn screenshot(&self, _q: Quality) -> Result<Image, Error> {
        Ok(Image {
            width: 360,
            height: 800,
            format: ImageFormat::Png,
            bytes: PNG.to_vec(),
        })
    }
}

#[async_trait]
impl DeviceInput for Pixels {
    async fn gesture(&self, g: Gesture) -> Result<(), Error> {
        self.0.gesture(g).await
    }
    async fn key(&self, k: Key) -> Result<(), Error> {
        self.0.key(k).await
    }
    async fn button(&self, b: Button) -> Result<(), Error> {
        self.0.button(b).await
    }
    async fn text(&self, t: TextInput) -> Result<(), Error> {
        self.0.text(t).await
    }
    async fn clipboard(&self, op: ClipboardOp) -> Result<Option<String>, Error> {
        self.0.clipboard(op).await
    }
}

#[async_trait]
impl DeviceApps for Pixels {
    async fn open_url(&self, u: &Url, app: Option<&AppId>) -> Result<Option<AppId>, Error> {
        self.0.open_url(u, app).await
    }
    async fn apps(&self) -> Result<Vec<App>, Error> {
        self.0.apps().await
    }
    async fn launch(&self, app: &AppId, fresh: bool) -> Result<(), Error> {
        self.0.launch(app, fresh).await
    }
    async fn foreground(&self) -> Result<Option<AppId>, Error> {
        self.0.foreground().await
    }
}

impl DeviceObserve for Pixels {}

#[async_trait]
impl DeviceEnvironment for Pixels {
    async fn shell(
        &self,
        req: &phonedriver_core::device::ShellRequest,
    ) -> Result<phonedriver_core::device::ShellReply, Error> {
        self.0.shell(req).await
    }
}

impl DeviceFiles for Pixels {}

pub struct OneDevice(pub Arc<dyn Device>);

#[async_trait]
impl DeviceSource for OneDevice {
    async fn list(&self) -> Result<Vec<Listed>, Error> {
        Ok(vec![Listed {
            id: "fake:1".into(),
            model: "Fake".into(),
            os: Some("FakeOS 1".into()),
            tier: "fake".into(),
            capabilities: self.0.info().capabilities,
        }])
    }
    async fn connect(&self, _id: &str) -> Result<Arc<dyn Device>, Error> {
        Ok(self.0.clone())
    }
}

pub fn pixel_device(trees: Vec<RawTree>) -> Arc<dyn Device> {
    let fake = Arc::new(FakeDevice::new(trees));
    let mut info = fake.info().clone();
    info.capabilities |= Capabilities::SCREENSHOT;
    Arc::new(Pixels(fake, info))
}

fn test_root(home: &std::path::Path) -> std::path::PathBuf {
    if home.join("store.db").exists() {
        home.to_path_buf()
    } else if home.join("pd").join("store.db").exists() {
        home.join("pd")
    } else {
        home.to_path_buf()
    }
}

pub fn trace_events(home: &std::path::Path) -> Vec<serde_json::Value> {
    let root = test_root(home);
    let Ok(conn) = phonedriver_core::store::open(&root) else {
        return Vec::new();
    };
    let Ok(mut stmt) = conn.prepare(
        "SELECT t_ms, session, device, method, params, ok, summary, ms, settle_ms, changed, new_screen, extra, screen_sha256 FROM events ORDER BY id",
    ) else {
        return Vec::new();
    };
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, Option<i64>>(8)?,
                r.get::<_, Option<i64>>(9)?,
                r.get::<_, Option<i64>>(10)?,
                r.get::<_, Option<String>>(11)?,
                r.get::<_, Option<String>>(12)?,
            ))
        })
        .ok();
    let Some(rows) = rows else { return Vec::new() };
    rows.filter_map(Result::ok)
        .map(|(t, session, device, method, params, ok, summary, ms, settle_ms, changed, new_screen, extra, screen)| {
            let mut value = serde_json::json!({
                "t": t,
                "session": session,
                "device": device,
                "method": method,
                "params": serde_json::from_str::<serde_json::Value>(&params).unwrap_or(serde_json::Value::Null),
                "ok": ok != 0,
                "reply": summary,
                "ms": ms,
                "settle_ms": settle_ms,
                "changed": changed.map(|v| v != 0),
                "new_screen": new_screen.map(|v| v != 0),
                "screen": screen,
            });
            if let Some(extra) = extra
                && let Ok(serde_json::Value::Object(map)) =
                    serde_json::from_str::<serde_json::Value>(&extra)
            {
                for (k, v) in map {
                    value[k] = v;
                }
            }
            value
        })
        .collect()
}

pub fn trace_text(home: &std::path::Path) -> String {
    trace_events(home)
        .into_iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn count(home: &std::path::Path, sql: &str) -> i64 {
    let root = test_root(home);
    let Ok(conn) = phonedriver_core::store::open(&root) else {
        return 0;
    };
    conn.query_row(sql, [], |r| r.get(0)).unwrap_or(0)
}
