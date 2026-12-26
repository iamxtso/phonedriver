use crate::fakes;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use fakes::tree;
use phonedriver::daemon::{Config, Daemon, DeviceSource, Listed};
use phonedriver_core::device::{Device, DeviceCore, DisplayMode};
use phonedriver_core::error::Error;
use phonedriver_core::testing::FakeDevice;
use serde_json::{Value, json};

struct Source {
    screens: Vec<(&'static str, Arc<FakeDevice>)>,
    connected: Mutex<Vec<(String, DisplayMode)>>,
}

#[async_trait]
impl DeviceSource for Source {
    async fn list(&self) -> Result<Vec<Listed>, Error> {
        Ok(vec![Listed {
            id: "fake:1".into(),
            model: "Fake".into(),
            os: None,
            tier: "fake".into(),
            capabilities: self.screens[0].1.info().capabilities,
        }])
    }

    async fn connect(&self, id: &str) -> Result<Arc<dyn Device>, Error> {
        self.connect_on(id, DisplayMode::Main).await
    }

    async fn connect_on(&self, id: &str, display: DisplayMode) -> Result<Arc<dyn Device>, Error> {
        self.connected
            .lock()
            .unwrap()
            .push((id.to_string(), display));
        let (_, device) = self
            .screens
            .iter()
            .find(|(known, _)| *known == id)
            .unwrap_or_else(|| panic!("the daemon asked for {id}"));
        Ok(device.clone())
    }
}

fn setup() -> (Arc<Daemon>, Arc<Source>, tempfile::TempDir) {
    let source = Arc::new(Source {
        screens: vec![
            (
                "fake:1",
                Arc::new(FakeDevice::new(vec![tree(&["Main screen"])])),
            ),
            (
                "fake:1+a",
                Arc::new(FakeDevice::new(vec![tree(&["Lane a screen"])]).on_hidden_display(7)),
            ),
            (
                "fake:1+b",
                Arc::new(FakeDevice::new(vec![tree(&["Lane b screen"])]).on_hidden_display(8)),
            ),
        ],
        connected: Mutex::new(Vec::new()),
    });
    let home = tempfile::tempdir().unwrap();
    let d = Daemon::new(
        source.clone(),
        Config {
            home: phonedriver_core::home::Roots::isolated(home.path()),
        },
    );
    (d, source, home)
}

async fn snapshot(d: &Daemon, session: &str, device: Option<&str>) -> Value {
    d.call(session, "snapshot", json!({"device": device}))
        .await
        .unwrap_or_else(|e| panic!("snapshot on {device:?} failed: {e:?}"))
}

#[tokio::test(start_paused = true)]
async fn two_sessions_work_on_two_lanes_at_once() {
    let (d, _source, _home) = setup();

    let a = snapshot(&d, "one", Some("fake:1+a")).await;
    let b = snapshot(&d, "two", Some("fake:1+b")).await;
    assert!(a.to_string().contains("Lane a screen"), "{a}");
    assert!(b.to_string().contains("Lane b screen"), "{b}");
}
