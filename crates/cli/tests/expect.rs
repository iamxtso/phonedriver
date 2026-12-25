use std::sync::{Arc, Mutex};

use crate::fakes::OneDevice;
use phonedriver::daemon::rpc::RpcError;
use phonedriver::daemon::{Config, Daemon};
use phonedriver_core::device::Device;
use phonedriver_core::geometry::Scale;
use phonedriver_core::raw::RawTree;
use phonedriver_core::testing::{Call, FakeDevice};
use serde_json::{Value, json};

const APP: &str = "com.example.chrome";

fn screen(texts: &[&str], buttons: &[&str]) -> RawTree {
    let mut nodes = vec![
        r#"{"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,800],"f":"vVe"}"#
            .to_string(),
    ];
    for (i, t) in texts.iter().enumerate() {
        let top = 20 + 40 * i as i32;
        nodes.push(format!(
            r#"{{"p":0,"w":1,"cls":"android.widget.TextView","text":"{t}","b":[0,{top},360,{}],"f":"vVe"}}"#,
            top + 30
        ));
    }
    for (i, t) in buttons.iter().enumerate() {
        let top = 300 + 100 * i as i32;
        nodes.push(format!(
            r#"{{"p":0,"w":1,"cls":"android.widget.Button","text":"{t}","b":[0,{top},360,{}],"f":"vVe","a":["tap"]}}"#,
            top + 60
        ));
    }
    let json = format!(
        r#"{{"windows":[{{"id":1,"type":"application","package":"{APP}","bounds":[0,0,360,800]}}],"nodes":[{}]}}"#,
        nodes.join(",")
    );
    RawTree::from_android_json(&json, Scale { density: 1.0 }).unwrap()
}

fn button_at(y: f32, buttons: &[&str]) -> Option<String> {
    let i = ((y - 300.0) / 100.0).floor();
    (i >= 0.0).then(|| buttons.get(i as usize).map(|b| b.to_string()))?
}

struct Rig {
    d: Arc<Daemon>,
    fake: Arc<FakeDevice>,
    _home: tempfile::TempDir,
}

type Script = Vec<(&'static str, Vec<&'static str>, Vec<&'static str>)>;

fn rig(first: (&[&str], &[&str]), after: Script) -> Rig {
    let fake = Arc::new(FakeDevice::new(vec![screen(first.0, first.1)]));
    fake.install(&[(APP, "Chrome")]);
    let shown: Arc<Mutex<Vec<String>>> = Arc::default();
    let buttons: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(
        first.1.iter().map(ToString::to_string).collect(),
    ));
    let (seen, on) = (shown.clone(), buttons.clone());
    fake.on_gesture(move |g| {
        let at = g.fingers.first()?.first()?.at;
        let now: Vec<String> = on.lock().unwrap().clone();
        let refs: Vec<&str> = now.iter().map(String::as_str).collect();
        let label = button_at(at.y, &refs)?;
        seen.lock().unwrap().push(label.clone());
        let (_, texts, next) = after.iter().find(|(b, ..)| *b == label)?.clone();
        *on.lock().unwrap() = next.iter().map(ToString::to_string).collect();
        Some(vec![screen(&texts, &next)])
    });
    let home = tempfile::tempdir().unwrap();
    let device: Arc<dyn Device> = fake.clone();
    let d = Daemon::new(
        Arc::new(OneDevice(device)),
        Config {
            home: home.path().to_path_buf(),
        },
    );
    Rig {
        d,
        fake,
        _home: home,
    }
}

impl Rig {
    async fn call(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        self.d.call("s", method, params).await
    }

    async fn ok(&self, method: &str, params: Value) -> Value {
        self.call(method, params)
            .await
            .unwrap_or_else(|e| panic!("{method} failed: {e:?}"))
    }

    async fn launch(&self, expect: &[&str]) -> Result<Value, RpcError> {
        let p = json!({"action": {"kind": "launch", "app": "Chrome"}, "expect": expect});
        self.call("act", p).await
    }

    fn taps(&self) -> usize {
        self.fake
            .calls()
            .iter()
            .filter(|c| matches!(c, Call::Gesture(_)))
            .count()
    }
}

fn first_run() -> Script {
    vec![
        (
            "Stay signed out",
            vec!["Make it yours"],
            vec!["No thanks", "Turn on sync"],
        ),
        ("No thanks", vec!["Search or type URL"], vec!["Menu"]),
    ]
}

#[tokio::test(start_paused = true)]
async fn a_launch_dismisses_the_first_run_screens_its_orders_name_and_says_so() {
    let rig = rig((&["Sign in"], &["Stay signed out", "Sign in"]), first_run());
    let r = rig
        .launch(&["dismiss:\"Stay signed out\"", "dismiss:\"No thanks\""])
        .await
        .unwrap();
    assert_eq!(
        r["summary"],
        "launched Chrome · dismissed \"Stay signed out\", \"No thanks\" (standing orders)",
        "{r}"
    );
    assert_eq!(rig.taps(), 2);
    assert_eq!(
        r["dismissed"],
        json!([
            {"label": "Stay signed out", "did": "dismissed"},
            {"label": "No thanks", "did": "dismissed"}
        ])
    );
    let text = r["observation"]["text"].as_str().unwrap();
    assert!(text.contains("Search or type URL"), "{text}");
}

#[tokio::test(start_paused = true)]
async fn a_label_on_an_ordinary_screen_after_a_tap_is_never_tapped() {
    let rig = rig(
        (&["Home"], &["Open offers"]),
        vec![("Open offers", vec!["Offers"], vec!["No thanks", "Menu"])],
    );
    rig.launch(&[]).await.unwrap();
    let p = json!({
        "action": {"kind": "tap", "target": {"text": "Open offers"}},
        "expect": ["dismiss:\"No thanks\""]
    });
    let r = rig.ok("act", p).await;
    assert!(!r["summary"].as_str().unwrap().contains("dismissed"), "{r}");
    assert_eq!(rig.taps(), 1);
}
