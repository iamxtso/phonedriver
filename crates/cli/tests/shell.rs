use crate::fakes;

use std::sync::Arc;

use async_trait::async_trait;
use fakes::tree;
use phonedriver::daemon::{Config, Daemon, DeviceSource, Listed};
use phonedriver_core::device::{Capabilities, Device, DeviceCore, ShellReply};
use phonedriver_core::error::Error;
use phonedriver_core::testing::FakeDevice;
use serde_json::{Value, json};

struct One {
    id: &'static str,
    fake: Arc<FakeDevice>,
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

fn setup(id: &'static str, fake: FakeDevice) -> (Arc<Daemon>, Arc<FakeDevice>, tempfile::TempDir) {
    let fake = Arc::new(fake);
    let home = tempfile::tempdir().unwrap();
    let d = Daemon::new(
        Arc::new(One {
            id,
            fake: fake.clone(),
        }),
        Config {
            home: phonedriver_core::home::Roots::isolated(home.path()),
        },
    );
    (d, fake, home)
}

fn polled(trees: Vec<phonedriver_core::raw::RawTree>) -> FakeDevice {
    FakeDevice::new(trees).lacking(Capabilities::FRAMES)
}

async fn ok(d: &Daemon, method: &str, params: Value) -> Value {
    d.call("default", method, params)
        .await
        .unwrap_or_else(|e| panic!("{method} failed: {e:?}"))
}

fn command(c: &str) -> Value {
    json!({"command": c})
}

#[tokio::test(start_paused = true)]
async fn a_command_that_only_reads_returns_exit_and_trimmed_output_without_a_screen_part() {
    let (d, fake, _home) = setup("fake:1", polled(vec![tree(&["One"])]));
    fake.answer_shell(ShellReply {
        exit: 0,
        stdout: (1..=100).map(|n| format!("row {n}\r\n")).collect(),
        ..Default::default()
    });
    let r = ok(&d, "shell", command("dumpsys window")).await;
    assert_eq!(r["exit"], 0);
    assert_eq!(r["omitted"], 60);
    let out = r["output"].as_str().unwrap();
    assert!(out.starts_with("row 1\nrow 2\n"), "{out}");
    assert!(out.contains("… 60 more lines"), "{out}");
    assert!(r.get("action").is_none(), "{r}");
    let r = ok(
        &d,
        "shell",
        json!({"command": "dumpsys window", "grep": "row 9", "head": 3}),
    )
    .await;
    assert_eq!(
        r["output"],
        "row 9\nrow 90\nrow 91\n… 8 more lines. Narrow it with grep, or set head to 0 for all."
    );
}

#[tokio::test(start_paused = true)]
async fn a_secret_command_is_never_echoed_back_in_the_summary_or_the_output() {
    let (d, fake, _home) = setup("fake:1", polled(vec![tree(&["One"]), tree(&["Two"])]));
    let c = "cmd wifi connect-network x wpa2 hunter2hunter2";
    fake.answer_shell(ShellReply {
        exit: 1,
        stdout: format!("failed: {c}\n"),
        ..Default::default()
    });
    let r = ok(&d, "shell", json!({"command": c, "secret": true})).await;
    assert_eq!(r["exit"], 1);
    assert!(!r.to_string().contains("hunter2"), "{r}");
    assert_eq!(r["output"], "failed: •••");
}
