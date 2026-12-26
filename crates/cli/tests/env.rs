use crate::fakes;

use std::sync::Arc;

use async_trait::async_trait;
use fakes::tree;
use phonedriver::daemon::{Config, Daemon, DeviceSource, Listed};
use phonedriver_core::device::{Capabilities, Device, DeviceCore};
use phonedriver_core::error::Error;
use phonedriver_core::testing::FakeDevice;
use serde_json::{Value, json};

struct One {
    fake: Arc<FakeDevice>,
    id: &'static str,
}

#[async_trait]
impl DeviceSource for One {
    async fn list(&self) -> Result<Vec<Listed>, Error> {
        Ok(vec![Listed {
            id: self.id.into(),
            model: "Fake".into(),
            os: None,
            tier: "fake".into(),
            capabilities: self.fake.info().capabilities,
        }])
    }
    async fn connect(&self, _id: &str) -> Result<Arc<dyn Device>, Error> {
        Ok(self.fake.clone())
    }
}

fn daemon_for(fake: &Arc<FakeDevice>, home: &tempfile::TempDir, id: &'static str) -> Arc<Daemon> {
    Daemon::new(
        Arc::new(One {
            fake: fake.clone(),
            id,
        }),
        Config {
            home: phonedriver_core::home::Roots::isolated(home.path()),
        },
    )
}

fn setup() -> (Arc<Daemon>, Arc<FakeDevice>, tempfile::TempDir) {
    let fake = Arc::new(FakeDevice::new(vec![tree(&["One"])]).lacking(Capabilities::FRAMES));
    fake.with_env(&[
        ("locale", Some("en-US")),
        ("tz", Some("America/New_York")),
        ("clock", None),
        ("font", Some("1.0")),
        ("theme", Some("light")),
        ("animations", None),
    ]);
    fake.with_demo(&[
        ("global/sysui_demo_allowed", Some("0")),
        ("global/sysui_tuner_demo_on", None),
    ]);
    let home = tempfile::tempdir().unwrap();
    (daemon_for(&fake, &home, "fake:1"), fake, home)
}

async fn env(d: &Daemon, params: Value) -> Value {
    d.call("default", "env", params)
        .await
        .unwrap_or_else(|e| panic!("env failed: {e:?}"))
}

fn value(fake: &FakeDevice, key: &str) -> Option<String> {
    fake.env_values().unwrap()[key].clone()
}

fn record_exists(home: &tempfile::TempDir) -> bool {
    fakes::count(
        home.path(),
        "SELECT count(*) FROM env_before WHERE device = 'fake:1'",
    ) > 0
}

#[tokio::test(start_paused = true)]
async fn restore_puts_every_value_back_and_removes_the_record() {
    let (d, fake, home) = setup();
    env(
        &d,
        json!({"action": "set", "values": {"locale": "ja-JP", "clock": "24", "theme": "dark", "animations": "off"}}),
    )
    .await;
    let r = env(&d, json!({"action": "restore"})).await;
    assert_eq!(r["state"], "free", "{r}");
    assert!(
        r["line"].as_str().unwrap().starts_with("ok put back "),
        "{r}"
    );
    assert_eq!(value(&fake, "locale").as_deref(), Some("en-US"));
    assert_eq!(value(&fake, "clock"), None, "absent before, removed after");
    assert_eq!(value(&fake, "theme").as_deref(), Some("light"));
    assert_eq!(value(&fake, "animations"), None);
    assert!(!record_exists(&home));
    let again = env(&d, json!({"action": "restore"})).await;
    assert!(
        again["line"].as_str().unwrap().contains("nothing"),
        "{again}"
    );
}
