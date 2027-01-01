use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use phonedriver::daemon::rpc::RpcError;
use phonedriver::daemon::{Booted, Config, Daemon, DeviceSource, Listed, named};
use phonedriver_core::device::{
    AppId, Capabilities, Device, DeviceApps, DeviceCore, FieldWindow, FrameRef, TextInput,
};
use phonedriver_core::error::{DeviceSummary, Error};
use phonedriver_core::geometry::{Point, Rect};
use phonedriver_core::raw::RawTree;
use phonedriver_core::testing::{Call, FakeDevice};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

fn tree(labels: &[&str]) -> RawTree {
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

fn tree_with_window(over_window: &str, over_nodes: &str) -> RawTree {
    let json = format!(
        r#"{{"windows":[{over_window}{{"id":1,"type":"application","package":"com.example","bounds":[0,0,360,800]}}],"nodes":[
        {{"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,800],"f":"vVe"}},
        {{"p":0,"w":1,"cls":"android.widget.Button","text":"One","b":[0,100,360,160],"f":"vVe","a":["tap"]}}{over_nodes}]}}"#
    );
    RawTree::from_android_json(&json, 1.0).unwrap()
}

fn field_tree(value: &str, password: bool) -> RawTree {
    let flags = if password { "vVeEFP" } else { "vVeEF" };
    let json = format!(
        r#"{{"windows":[{{"id":1,"type":"application","package":"com.example","bounds":[0,0,360,800]}}],"nodes":[
        {{"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,800],"f":"vVe"}},
        {{"p":0,"w":1,"cls":"android.widget.EditText","text":"{value}","desc":"Field","b":[0,100,360,160],"f":"{flags}","a":["tap","set_text"]}}]}}"#
    );
    RawTree::from_android_json(&json, 1.0).unwrap()
}

struct FakeSource {
    devices: Mutex<Vec<(Listed, Arc<FakeDevice>)>>,
    off: Mutex<Vec<DeviceSummary>>,
    never_connects: std::sync::atomic::AtomicBool,
}

impl FakeSource {
    fn with(trees: Vec<RawTree>) -> (Arc<FakeSource>, Arc<FakeDevice>) {
        Self::of(FakeDevice::new(trees))
    }

    fn polled(trees: Vec<RawTree>) -> (Arc<FakeSource>, Arc<FakeDevice>) {
        Self::of(FakeDevice::new(trees).lacking(Capabilities::FRAMES))
    }

    fn of(fake: FakeDevice) -> (Arc<FakeSource>, Arc<FakeDevice>) {
        let fake = Arc::new(fake);
        let source = Arc::new(FakeSource {
            devices: Mutex::new(vec![(
                Listed {
                    id: "fake:1".into(),
                    model: "Fake".into(),
                    os: Some("FakeOS 1".into()),
                    tier: "fake".into(),
                    capabilities: fake.info().capabilities,
                },
                fake.clone(),
            )]),
            off: Mutex::new(vec![]),
            never_connects: Default::default(),
        });
        (source, fake)
    }
}

#[async_trait]
impl DeviceSource for FakeSource {
    async fn list(&self) -> Result<Vec<Listed>, Error> {
        Ok(self
            .devices
            .lock()
            .unwrap()
            .iter()
            .map(|(l, _)| l.clone())
            .collect())
    }

    async fn connect(&self, id: &str) -> Result<Arc<dyn Device>, Error> {
        if self
            .never_connects
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            std::future::pending::<()>().await;
        }
        self.devices
            .lock()
            .unwrap()
            .iter()
            .find(|(l, _)| l.id == id)
            .map(|(_, d)| d.clone() as Arc<dyn Device>)
            .ok_or(Error::NoDevice {
                requested: None,
                connected: vec![],
                unasked: vec![],
                off: vec![],
            })
    }

    async fn off(&self) -> Vec<DeviceSummary> {
        self.off.lock().unwrap().clone()
    }

    async fn boot(&self, name: &str) -> Result<Option<Booted>, Error> {
        let mut off = self.off.lock().unwrap();
        let Some(at) = off.iter().position(|d| named(name, &d.id, &d.model)) else {
            return Ok(None);
        };
        let device = off.remove(at);
        let fake = Arc::new(FakeDevice::new(vec![]));
        self.devices.lock().unwrap().push((
            Listed {
                id: device.id.clone(),
                model: device.model.clone(),
                os: Some(device.os.clone()),
                tier: "fake".into(),
                capabilities: fake.info().capabilities,
            },
            fake,
        ));
        Ok(Some(Booted {
            device,
            already: false,
        }))
    }
}

fn daemon(source: Arc<FakeSource>) -> (Arc<Daemon>, tempfile::TempDir) {
    let home = tempfile::tempdir().unwrap();
    let d = Daemon::new(
        source,
        Config {
            home: phonedriver_core::home::Roots::isolated(home.path()),
        },
    );
    (d, home)
}

async fn ok(d: &Daemon, session: &str, method: &str, params: Value) -> Value {
    d.call(session, method, params)
        .await
        .unwrap_or_else(|e| panic!("{method} failed: {e:?}"))
}

async fn err(d: &Daemon, session: &str, method: &str, params: Value) -> RpcError {
    d.call(session, method, params)
        .await
        .expect_err("expected an error")
}

fn tap_ref(r: &str) -> Value {
    json!({"action": {"kind": "tap", "target": {"ref": r}}})
}

fn tap_point(x: f32, y: f32) -> Value {
    json!({"action": {"kind": "tap", "target": {"point": {"x": x, "y": y}}}})
}

fn big_frame(seq: u64) -> FrameRef {
    FrameRef {
        seq,
        shown_by: None,
        device_us: None,
        changed_area_pt2: 10_000.0,
        changed_box: Some(Rect {
            x: 0.0,
            y: 100.0,
            w: 360.0,
            h: 300.0,
        }),
    }
}

#[tokio::test]
async fn hello_accepts_the_same_version_and_rejects_another_with_32010() {
    let (source, _) = FakeSource::with(vec![tree(&["One"])]);
    let (d, _home) = daemon(source);
    let r = ok(
        &d,
        "default",
        "hello",
        json!({"version": env!("CARGO_PKG_VERSION"), "client": "test"}),
    )
    .await;
    assert_eq!(r["version"], env!("CARGO_PKG_VERSION"));
    assert!(r["pid"].as_u64().unwrap() > 0);
    assert_eq!(r["check_same"], true, "{r}");
    let e = err(
        &d,
        "default",
        "hello",
        json!({"version": "0.0.1", "client": "test"}),
    )
    .await;
    assert_eq!(e.code, -32010);
    assert_eq!(e.data["daemon_version"], env!("CARGO_PKG_VERSION"));
}

#[tokio::test(start_paused = true)]
async fn act_tap_resolves_the_ref_on_a_fresh_tree_and_taps_its_center_in_points() {
    let (source, fake) = FakeSource::with(vec![tree(&["One", "Two", "Three"])]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let r = ok(&d, "default", "act", tap_ref("e3")).await;
    assert_eq!(r["summary"], "tapped @e3 \"Three\"", "{r}");
    assert_eq!(r["at"], json!({"x": 180.0, "y": 330.0}), "{r}");
    let Call::Gesture(g) = fake.calls().pop().unwrap() else {
        panic!("no gesture")
    };
    assert_eq!(g.fingers.len(), 1);
    assert_eq!(g.fingers[0][0].at, Point { x: 180.0, y: 330.0 });
}

#[tokio::test(start_paused = true)]
async fn a_small_floating_window_of_another_app_is_not_reported_over_the_screen() {
    let capsule = tree_with_window(
        r#"{"id":9,"type":"system","package":"com.sgmw.voice_engine","layer":3,"bounds":[23,12,79,48]},"#,
        r#",{"p":-1,"w":9,"cls":"android.view.View","id":"com.sgmw.voice_engine:id/main_mic_iv","b":[23,12,79,48],"f":"vVe","a":["tap"]}"#,
    );
    let (source, _) = FakeSource::with(vec![capsule]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let r = ok(&d, "default", "act", tap_ref("e1")).await;
    assert_eq!(r["summary"], "tapped @e1 \"One\"", "{r}");

    let banner = tree_with_window(
        r#"{"id":9,"type":"system","package":"com.android.systemui","layer":2,"bounds":[0,0,360,120]},"#,
        r#",{"p":-1,"w":9,"cls":"android.widget.TextView","text":"Banner","b":[0,0,360,120],"f":"vVe"}"#,
    );
    let (source, _) = FakeSource::with(vec![banner]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let r = ok(&d, "default", "act", tap_ref("e1")).await;
    assert_eq!(
        r["summary"], "tapped @e1 \"One\" · another app (System UI) is over the screen",
        "{r}"
    );
}

/// A row whose custom view toggles only on its right side (the T527 permission switches): the switch child it
/// carries is checkable with no click action of its own, and a tap on the row must go to that switch, not the row's
/// middle.
#[tokio::test(start_paused = true)]
async fn a_tap_on_a_row_that_holds_a_checkable_switch_taps_the_switch() {
    let json = r#"{"windows":[{"id":1,"type":"application","package":"com.sgmw.systemsettings","bounds":[0,0,360,800]}],
        "nodes":[
        {"p":-1,"w":1,"cls":"android.view.ViewGroup","b":[0,0,360,800],"f":"vVe"},
        {"p":0,"w":1,"cls":"android.widget.LinearLayout","id":"com.sgmw.systemsettings:id/swt_per_detail","b":[20,100,340,180],"f":"vVe","a":["tap"]},
        {"p":1,"w":1,"cls":"android.widget.TextView","text":"麦克风权限","b":[40,110,160,140],"f":"vVe"},
        {"p":1,"w":1,"cls":"android.widget.TextView","text":"关闭后，电话将无法使用","b":[40,145,220,170],"f":"vVe"},
        {"p":1,"w":1,"cls":"android.widget.Switch","desc":"麦克风权限","id":"com.sgmw.systemsettings:id/switchtext_switch","b":[260,115,320,145],"f":"vVecC"}]}"#;
    let (source, fake) = FakeSource::with(vec![RawTree::from_android_json(json, 1.0).unwrap()]);
    let (d, _home) = daemon(source);
    let snap = ok(&d, "default", "snapshot", json!({})).await;
    let text = snap["text"]
        .as_str()
        .or_else(|| snap["observation"]["text"].as_str())
        .unwrap_or_else(|| panic!("{snap}"));
    assert!(text.contains("switch \"麦克风权限\" on"), "{text}");
    let r = ok(&d, "default", "act", tap_ref("e1")).await;
    let Call::Gesture(g) = fake.calls().pop().unwrap() else {
        panic!("no gesture: {r}");
    };
    assert_eq!(
        g.fingers[0][0].at,
        Point { x: 290.0, y: 130.0 },
        "summary: {}",
        r["summary"]
    );
}

#[tokio::test(start_paused = true)]
async fn act_on_a_ref_the_screen_no_longer_has_is_stale_with_the_closest_element() {
    let (source, fake) = FakeSource::with(vec![
        tree(&["One", "Two", "Three"]),
        tree(&["One", "Two", "Four", "Three"]),
        tree(&["One", "Two"]),
    ]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let moved = ok(&d, "default", "act", tap_ref("e3")).await;
    assert_eq!(moved["summary"], "tapped @e3 \"Three\"", "{moved}");
    assert_eq!(moved["at"], json!({"x": 180.0, "y": 430.0}), "{moved}");
    let e = err(&d, "default", "act", tap_ref("e3")).await;
    assert_eq!(e.code, -32006);
    assert!(
        e.data["hint"]
            .as_str()
            .unwrap()
            .contains("as you last saw it")
    );
    assert_eq!(e.data["screen"], "", "{e:?}");
    assert_eq!(fake.calls().len(), 1);
}

/// Seen 2026-11-20 on an iPhone on Wi-Fi: after the phone dropped off, a call's reconnect never returned, and
/// `devices` waited behind it for every client.
#[tokio::test]
async fn devices_answers_while_a_call_waits_on_a_device_that_never_connects() {
    let (source, _) = FakeSource::with(vec![tree(&["One"])]);
    source
        .never_connects
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let (d, _home) = daemon(source);
    let stuck = tokio::spawn({
        let d = d.clone();
        async move { d.call("x", "snapshot", json!({})).await }
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    let listed = tokio::time::timeout(Duration::from_secs(2), ok(&d, "y", "devices", json!({})))
        .await
        .expect("devices waited for the call that never connects");
    assert_eq!(listed[0]["leased_by"], "x");
    assert_eq!(listed[0]["lease_idle_s"], 0);
    stuck.abort();
}

#[tokio::test(start_paused = true)]
async fn act_returns_a_diff_after_the_tree_changes_and_the_screen_goes_quiet() {
    let (source, fake) = FakeSource::with(vec![
        tree(&["One", "Two", "Three"]),
        tree(&["One", "Two", "Three!"]),
    ]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        fake.push_frame(big_frame(1));
    });
    let r = ok(&d, "default", "act", tap_point(10.0, 10.0)).await;
    assert_eq!(r["settled"], true);
    assert_eq!(r["changed"], true);
    assert_eq!(r["observation"]["kind"], "diff");
    let ms = r["settle_ms"].as_u64().unwrap();
    assert!((340..=420).contains(&ms), "settle_ms {ms}");
    let text = r["observation"]["text"].as_str().unwrap();
    assert_eq!(
        text,
        "- @e3
+ @e4 button \"Three!\""
    );
}

#[tokio::test(start_paused = true)]
async fn an_action_replies_with_the_tree_that_stopped_changing_not_the_one_caught_mid_transition() {
    let (source, fake) = FakeSource::with(vec![
        tree(&["One", "Two"]),
        tree(&["One"]),
        tree(&["Dialog", "Cancel", "OK"]),
    ]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        fake.push_frame(big_frame(1));
    });
    let r = ok(&d, "default", "act", tap_point(10.0, 10.0)).await;
    let text = r["observation"]["text"].as_str().unwrap();
    assert!(text.contains("\"Dialog\""), "{text}");
    assert!(text.contains("\"OK\""), "{text}");
}

#[tokio::test(start_paused = true)]
async fn act_on_a_screen_that_never_stops_changing_is_ok_unsettled_and_wait_settled_fails() {
    let (source, fake) = FakeSource::with(vec![tree(&["One"])]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let pusher = tokio::spawn(async move {
        for seq in 1..400 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            fake.push_frame(big_frame(seq));
        }
    });
    let r = ok(&d, "default", "act", tap_point(10.0, 10.0)).await;
    assert_eq!(r["ok"], true);
    assert_eq!(r["settled"], false);
    assert!(r["observation"]["still_changing"].is_object(), "{r}");
    let e = err(
        &d,
        "default",
        "wait",
        json!({"condition": {"settled": true}, "timeout_ms": 2000}),
    )
    .await;
    assert_eq!(e.code, -32012);
    pusher.abort();
}

#[cfg(unix)]
#[tokio::test]
async fn the_socket_file_is_0600_and_its_directory_0700() {
    use std::os::unix::fs::PermissionsExt;
    let (source, _) = FakeSource::with(vec![]);
    let (d, home) = daemon(source);
    let path = home.path().join("run").join("daemon.sock");
    let serving = tokio::spawn(d.clone().serve(path.clone()));
    wait_for_socket(&path).await;
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(path.parent().unwrap()), 0o700);
    d.shutdown();
    serving.await.unwrap().unwrap();
}

fn local_socket(home: &Path, name: &str) -> PathBuf {
    if cfg!(windows) {
        let scope = home.file_name().unwrap().to_string_lossy();
        PathBuf::from(format!(
            r"\\.\pipe\phonedriver-test-{}-{scope}-{name}",
            std::process::id()
        ))
    } else {
        home.join(name)
    }
}

async fn wait_for_socket(path: &Path) {
    for _ in 0..200 {
        if phonedriver::daemon::socket::connect(path).await.is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no socket at {}", path.display());
}

async fn rpc(path: &Path, session: &str, method: &str, params: Value) -> Value {
    let stream = phonedriver::daemon::socket::connect(path).await.unwrap();
    let (read, mut write) = tokio::io::split(stream);
    let mut params = params;
    params["session"] = session.into();
    let req = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    write
        .write_all(format!("{req}\n").as_bytes())
        .await
        .unwrap();
    let mut line = String::new();
    BufReader::new(read).read_line(&mut line).await.unwrap();
    serde_json::from_str(&line).unwrap()
}

fn type_params(text: &str, secret: bool) -> Value {
    json!({"action": {"kind": "type", "text": text, "into": {"ref": "e1"}, "secret": secret}})
}

fn trace_text(home: &Path) -> String {
    crate::fakes::trace_text(home)
}

#[tokio::test(start_paused = true)]
async fn type_taps_the_field_sets_it_and_verifies_the_text_by_reading_it_back() {
    let (source, fake) = FakeSource::with(vec![
        field_tree("", false),
        field_tree("", false),
        field_tree("héllo 世界", false),
    ]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let r = ok(&d, "default", "act", type_params("héllo 世界", false)).await;
    assert_eq!(r["verified"], true, "{r}");
    assert_eq!(r["via"], "set");
    let calls = fake.calls();
    assert!(matches!(calls[0], Call::Gesture(_)), "{calls:?}");
    assert_eq!(
        calls[1],
        Call::Text(phonedriver_core::device::TextInput::SetValue(
            "héllo 世界".into()
        ))
    );
    let wrong = FakeSource::with(vec![
        field_tree("", false),
        field_tree("", false),
        field_tree("something else", false),
    ]);
    let (d2, _h) = daemon(wrong.0);
    ok(&d2, "default", "snapshot", json!({})).await;
    let r = ok(&d2, "default", "act", type_params("héllo", false)).await;
    assert_eq!(r["verified"], false);
}

fn two_fields_tree(email: &str, email_focused: bool) -> RawTree {
    let (email_flags, confirm_flags) = if email_focused {
        ("vVeEF", "vVeE")
    } else {
        ("vVeE", "vVeEF")
    };
    let json = format!(
        r#"{{"windows":[{{"id":1,"type":"application","package":"com.example","bounds":[0,0,360,800]}}],"nodes":[
        {{"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,800],"f":"vVe"}},
        {{"p":0,"w":1,"cls":"android.widget.EditText","text":"{email}","desc":"Email","b":[0,100,360,160],"f":"{email_flags}","a":["tap","set_text"]}},
        {{"p":0,"w":1,"cls":"android.widget.EditText","text":"x","desc":"Confirm","b":[0,200,360,260],"f":"{confirm_flags}","a":["tap","set_text"]}}]}}"#
    );
    RawTree::from_android_json(&json, 1.0).unwrap()
}

/// The app's window, number 1, with its fields, and over its foot a window of the same app, number `over`, with a
/// title and a field of its own that reads as focused too.
fn field_and_dialog_tree(over: Option<i32>) -> RawTree {
    let (window, nodes) = match over {
        Some(id) => (
            format!(
                r#",{{"id":{id},"type":"application","package":"com.example","layer":2,"bounds":[0,500,360,800]}}"#
            ),
            format!(
                r#",{{"p":-1,"w":{id},"cls":"android.widget.TextView","text":"Rename","b":[0,510,360,560],"f":"vVe"}},
                {{"p":-1,"w":{id},"cls":"android.widget.EditText","text":"y","desc":"Own","b":[0,600,360,660],"f":"vVeEF","a":["tap","set_text"]}}"#
            ),
        ),
        None => Default::default(),
    };
    let json = format!(
        r#"{{"windows":[{{"id":1,"type":"application","package":"com.example","layer":1,"bounds":[0,0,360,800]}}{window}],"nodes":[
        {{"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,400],"f":"vVe"}},
        {{"p":0,"w":1,"cls":"android.widget.EditText","text":"old","desc":"Email","b":[0,100,360,160],"f":"vVeEF","a":["tap","set_text"]}}{nodes}]}}"#
    );
    RawTree::from_android_json(&json, 1.0).unwrap()
}

/// A field whose window cannot take input focus, because another window of the app that was already up keeps it, gets
/// nothing, and neither does that window: the call names it (decision D948).
#[tokio::test(start_paused = true)]
async fn an_android_send_is_refused_while_another_window_of_the_app_keeps_input_focus() {
    for action in [
        json!({"kind": "type", "text": "mine", "into": {"text": "Email"}}),
        json!({"kind": "type", "text": "mine", "into": {"text": "Email"}, "append": true}),
        json!({"kind": "type", "text": "mine", "into": {"text": "Email"}, "mode": "keys", "submit": true}),
        json!({"kind": "clear", "target": {"text": "Email"}}),
    ] {
        let (source, fake) = FakeSource::of(
            FakeDevice::new(vec![field_and_dialog_tree(Some(2))])
                .with_id("android:emulator-5554")
                .moving_the_caret(),
        );
        let (d, _home) = daemon(source);
        ok(&d, "default", "snapshot", json!({})).await;
        fake.keys_stay_in_window(2);
        let e = err(&d, "default", "act", json!({"action": action})).await;
        assert!(
            e.message.contains(
                "input focus is in another window of com.example, the one showing \"Rename\""
            ) && e.message.contains("Nothing was sent"),
            "{action}: {e:?}"
        );
        assert!(
            !fake
                .calls()
                .iter()
                .any(|c| matches!(c, Call::Text(_) | Call::Key(_))),
            "{action}: {:?}",
            fake.calls()
        );
        assert_eq!(
            fake.keys_windows().first(),
            Some(&Some(FieldWindow {
                id: 1,
                beside: vec![2]
            })),
            "{action}"
        );
    }
}

/// A window's text is quoted whole or not at all: a part of it could hold part of a secret, which the reply's mask,
/// searching for whole secrets, would let through (decision D948).
#[tokio::test(start_paused = true)]
async fn an_android_refusal_never_quotes_a_part_of_the_other_windows_text() {
    let long = format!("Share the recovery phrase {} with care", "tulip ".repeat(8));
    let mut tree = field_and_dialog_tree(Some(2));
    for n in &mut tree.nodes {
        if n.label.as_deref() == Some("Rename") {
            n.label = Some(long.clone());
        }
    }
    let (source, fake) =
        FakeSource::of(FakeDevice::new(vec![tree]).with_id("android:emulator-5554"));
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    fake.keys_stay_in_window(2);
    let e = err(
        &d,
        "default",
        "act",
        json!({"action": {"kind": "type", "text": "mine", "into": {"text": "Email"}}}),
    )
    .await;
    assert!(
        e.message.contains(
            "input focus is in another window of com.example, so the field cannot get the keys"
        ),
        "{e:?}"
    );
}

/// An app that rewrites its field, in capitals say, reads like a held Shift, and typing there again can arrive short:
/// a keys text that reads back different is reported, never erased and typed again (decision D842).
#[tokio::test(start_paused = true)]
async fn keys_that_read_back_different_are_reported_and_never_typed_again() {
    for (append, before, shown, asked) in [
        (false, "", "HELLO WORLD 42!", "hello World 42!"),
        (false, "", "HELLO World", "Hello World"),
        (false, "", "HI! ok@1", "Hi! ok@1"),
        (true, "to ", "to BO@!", "bo@1"),
    ] {
        let (source, fake) = FakeSource::of(
            FakeDevice::new(vec![two_fields_tree(before, true)]).with_id("ios:00000000-FAKE"),
        );
        let (d, _home) = daemon(source);
        ok(&d, "default", "snapshot", json!({})).await;
        fake.on_text(move |_| Some(vec![two_fields_tree(shown, true)]));
        let params = json!({"action": {"kind": "type", "text": asked, "mode": "keys", "append": append,
            "into": {"text": "Email"}}});
        let r = ok(&d, "default", "act", params).await;
        assert_eq!(r["verified"], false, "{r}");
        assert!(
            r.to_string().contains(&format!("shows \\\"{shown}\\\"")),
            "{r}"
        );
        let typed: Vec<Call> = fake
            .calls()
            .into_iter()
            .filter(|c| matches!(c, Call::Text(TextInput::Keystrokes(k)) if k.contains(asked)))
            .collect();
        assert!(
            matches!(&typed[..], [Call::Text(TextInput::Keystrokes(k))] if k == asked),
            "{shown}: {typed:?}"
        );
    }
}

/// The two-field screen of another app, nothing focused.
fn another_apps_tree() -> RawTree {
    let json = r#"{"windows":[{"id":1,"type":"application","package":"com.apple.MobileSMS","bounds":[0,0,360,800]}],"nodes":[
        {"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,800],"f":"vVe"},
        {"p":0,"w":1,"cls":"android.widget.EditText","text":"","desc":"Message","b":[0,700,360,760],"f":"vVeEF","a":["tap","set_text"]}]}"#;
    RawTree::from_android_json(json, 1.0).unwrap()
}

/// On an iPhone or Simulator a tap can land on a notification banner as it arrives: the app that sent it opens over
/// the next second, and the keys that followed the tap went into it (decision D891). Nothing is typed unless the
/// field tapped has focus in the app it was aimed at, a moment after the tap when it had focus before it.
#[tokio::test(start_paused = true)]
async fn text_is_not_sent_once_the_tap_for_it_left_the_app_or_did_not_give_the_field_focus() {
    let ours = || two_fields_tree("", false);
    let cases = [
        (
            "the app left",
            ours(),
            another_apps_tree(),
            None,
            "focus moved to",
        ),
        (
            "the app left as it still named ours with the field focused",
            two_fields_tree("old", true),
            two_fields_tree("old", true),
            Some(another_apps_tree()),
            "focus moved to",
        ),
        (
            "the field never took focus",
            ours(),
            ours(),
            None,
            "did not take focus",
        ),
    ];
    let typed = json!({"action": {"kind": "type", "text": "stray", "mode": "keys",
        "into": {"text": "Email"}}});
    let cleared = json!({"action": {"kind": "clear", "target": {"text": "Email"}}});
    for ((case, before, after, later, said), (params, nothing)) in cases.iter().flat_map(|c| {
        [
            (c.clone(), (typed.clone(), "nothing was typed")),
            (c.clone(), (cleared.clone(), "nothing was cleared")),
        ]
    }) {
        // A field that had focus and holds text is tapped for its caret on an iPhone with nothing installed, which
        // can neither set a value nor select all; where a value can be set, `clear` of it needs no tap at all.
        let had_focus = case.ends_with("focused");
        if had_focus && params["action"]["kind"] == "clear" {
            continue;
        }
        let fake = FakeDevice::new(vec![before]).with_id("ios:00000000-FAKE");
        let fake = match had_focus {
            true => fake.lacking(Capabilities::TEXT_SET),
            false => fake,
        };
        let (source, fake) = FakeSource::of(fake);
        let (d, _home) = daemon(source);
        ok(&d, "default", "snapshot", json!({})).await;
        let weak = Arc::downgrade(&fake);
        fake.on_gesture(move |_| {
            if let Some(then) = later.clone() {
                let weak = weak.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(800)).await;
                    if let Some(fake) = weak.upgrade() {
                        fake.set_tree(then);
                    }
                });
            }
            Some(vec![after.clone()])
        });
        let e = err(&d, "default", "act", params.clone()).await;
        assert!(e.message.contains(said), "{case}: {e:?}");
        let nothing = [nothing, "Nothing was sent"];
        assert!(
            nothing.iter().any(|n| e.message.contains(n)),
            "{case} {params}: {e:?}"
        );
        assert!(
            !fake.calls().iter().any(|c| matches!(c, Call::Text(_))),
            "{case}: {:?}",
            fake.calls()
        );
    }
}

#[tokio::test]
async fn a_wait_or_a_waiting_assert_ends_when_its_client_goes_away_and_the_next_call_does_not_queue_behind_it()
 {
    let requests = [
        (
            "wait",
            json!({"condition": {"appears": {"text": "Never"}}, "timeout_ms": 30000}),
        ),
        (
            "assert",
            json!({"that": "text", "text": "Never", "timeout_ms": 30000}),
        ),
    ];
    for (method, mut params) in requests {
        let (source, _fake) = FakeSource::with(vec![tree(&["One"])]);
        let (d, home) = daemon(source);
        let path = local_socket(home.path(), "d.sock");
        tokio::spawn(d.clone().serve(path.clone()));
        wait_for_socket(&path).await;
        rpc(&path, "s", "snapshot", json!({})).await;
        let stream = phonedriver::daemon::socket::connect(&path).await.unwrap();
        let (read, mut write) = tokio::io::split(stream);
        params["session"] = json!("s");
        let req = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        write
            .write_all(format!("{req}\n").as_bytes())
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        drop(write);
        drop(read);
        let started = tokio::time::Instant::now();
        let reply = rpc(&path, "s", "snapshot", json!({})).await;
        assert!(reply.get("result").is_some(), "{reply}");
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the next call waited {:?} behind a {method} nobody was listening to",
            started.elapsed()
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_secret_the_field_reformats_is_masked_in_that_reply_and_on_later_screens() {
    let (source, fake) = FakeSource::polled(vec![field_tree("", false)]);
    fake.on_text(|_| Some(vec![field_tree("4000 1234 1234 1234", false)]));
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let typed = ok(&d, "default", "act", type_params("4000123412341234", true)).await;
    let shown = ok(&d, "default", "snapshot", json!({})).await;
    fake.set_tree(tree(&["Paid with 4000-1234-1234-1234"]));
    let receipt = ok(&d, "default", "snapshot", json!({})).await;
    for reply in [&typed, &shown, &receipt] {
        assert!(!reply.to_string().contains("1234 1234"), "{reply}");
        assert!(!reply.to_string().contains("1234-1234"), "{reply}");
    }
    assert!(
        shown["text"].as_str().unwrap().contains("\"•••\""),
        "{shown}"
    );
    assert!(
        receipt["text"]
            .as_str()
            .unwrap()
            .contains("\"Paid with •••\""),
        "{receipt}"
    );

    let (source, fake) = FakeSource::polled(vec![field_tree("", false)]);
    fake.on_text(|_| Some(vec![field_tree("+1 (KQX) WZ7-PL4", false)]));
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let typed = ok(&d, "default", "act", type_params("kqxwz7pl4", true)).await;
    let shown = ok(&d, "default", "snapshot", json!({})).await;
    for reply in [&typed, &shown] {
        assert!(!reply.to_string().contains("WZ7"), "{reply}");
    }
}

#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_screenshot_the_daemon_keeps_can_be_read_only_by_its_owner() {
    use std::os::unix::fs::PermissionsExt;
    let (source, _fake) =
        FakeSource::of(FakeDevice::new(vec![tree(&["One"])]).with_screenshot(fake_png()));
    let (d, _home) = daemon(source);
    let r = ok(&d, "default", "screenshot", json!({})).await;
    let path = std::path::PathBuf::from(r["path"].as_str().unwrap());
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600, "{}", path.display());
    assert_eq!(mode(path.parent().unwrap()), 0o700);
    assert_eq!(mode(path.parent().unwrap().parent().unwrap()), 0o700);
}

#[tokio::test(start_paused = true)]
async fn type_into_a_field_with_text_replaces_it_and_append_keeps_it() {
    use phonedriver_core::device::TextInput;
    let (source, fake) = FakeSource::with(vec![
        field_tree("10", false),
        field_tree("10", false),
        field_tree("07", false),
    ]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let r = ok(&d, "default", "act", type_params("07", false)).await;
    assert_eq!(r["verified"], true, "{r}");
    let calls = fake.calls();
    assert_eq!(calls[1], Call::Text(TextInput::SetValue("07".into())));

    let (source, fake) = FakeSource::of(FakeDevice::new(vec![
        field_tree("ab", false),
        field_tree("ab", false),
    ]));
    fake.on_text(|_| Some(vec![field_tree("abcd", false)]));
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let mut p = type_params("cd", false);
    p["action"]["append"] = json!(true);
    let r = ok(&d, "default", "act", p).await;
    assert_eq!(r["verified"], true, "{r}");
    assert_eq!(fake.calls()[1], Call::Text(TextInput::Paste("cd".into())));
}

#[tokio::test(start_paused = true)]
async fn a_malformed_action_names_the_missing_field_and_never_the_value() {
    let (source, _) = FakeSource::with(vec![tree(&["One"])]);
    let (d, _home) = daemon(source);
    let e = err(&d, "default", "act", json!({"action": {"kind": "open"}})).await;
    assert_eq!(e.code, -32602);
    assert!(e.message.contains("missing field `url`"), "{}", e.message);
    let e = err(
        &d,
        "default",
        "act",
        json!({"action": {"kind": "type", "text": "hunter2", "secret": "hunter2"}}),
    )
    .await;
    assert!(e.message.contains("expected a boolean"), "{}", e.message);
    assert!(!e.to_json().to_string().contains("hunter2"));
}

fn receipt(total: &str) -> RawTree {
    let json = format!(
        r#"{{"windows":[{{"id":1,"type":"application","package":"com.example","bounds":[0,0,360,800]}}],"nodes":[
        {{"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,800],"f":"vVe"}},
        {{"p":0,"w":1,"cls":"android.widget.TextView","text":"Total","b":[0,100,180,160],"f":"vVe"}},
        {{"p":0,"w":1,"cls":"android.widget.TextView","text":"{total}","b":[180,100,360,160],"f":"vVe"}},
        {{"p":0,"w":1,"cls":"android.widget.Button","text":"One","b":[0,200,360,260],"f":"vVe","a":["tap"]}},
        {{"p":0,"w":1,"cls":"android.widget.Button","text":"Two","b":[0,300,360,360],"f":"vVe","a":["tap"]}}]}}"#
    );
    RawTree::from_android_json(&json, 1.0).unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_check_in_a_batch_that_reads_another_value_stops_the_steps_after_it() {
    let (source, fake) = FakeSource::with(vec![receipt("€24.99")]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let r = ok(
        &d,
        "default",
        "batch",
        json!({"steps": [
            {"kind": "tap", "target": {"text": "One"}},
            {"kind": "check", "target": {"text": "Total"}, "equals": "€19.99"},
            {"kind": "tap", "target": {"text": "Two"}},
        ]}),
    )
    .await;
    assert_eq!(r["failed"]["step"], 2, "{r}");
    assert_eq!(r["failed"]["error"]["data"]["code_name"], "not_as_expected");
    assert_eq!(fake.calls().len(), 1, "{:?}", fake.calls());

    let r = ok(
        &d,
        "default",
        "batch",
        json!({"steps": [
            {"kind": "check", "target": {"text": "Total"}, "equals": "€24.99"},
            {"kind": "tap", "target": {"text": "Two"}},
        ]}),
    )
    .await;
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["steps"][0]["summary"], "\"Total\" = \"€24.99\"", "{r}");
    let e = err(
        &d,
        "default",
        "batch",
        json!({"steps": [{"kind": "check", "target": {"text": "Total"}, "equal": "x"}]}),
    )
    .await;
    assert!(e.message.contains("no `equal`"), "{e:?}");
}

/// A `check_same` the daemon cannot keep refuses the whole batch before its first step, so the tap in front of it
/// never happens: an unknown name, a forward reference, a name two checks took, a point, a ninth reading, and a step
/// this daemon would have to guess at.
#[tokio::test(start_paused = true)]
async fn a_check_same_that_cannot_be_kept_refuses_the_batch_before_any_step_runs() {
    let (source, fake) = FakeSource::with(vec![receipt("€24.99")]);
    let (d, _home) = daemon(source);
    let tap = json!({"kind": "tap", "target": {"text": "One"}});
    let check = |name: &str| json!({"kind": "check", "target": {"text": "Total"}, "as": name});
    let same =
        |from: &str| json!({"kind": "check_same", "target": {"text": "Total"}, "from": from});
    let nine: Vec<Value> = (0..9)
        .flat_map(|i| [check(&format!("t{i}")), same(&format!("t{i}"))])
        .collect();
    let mut over_limit = vec![tap.clone()];
    over_limit.extend(nine);
    over_limit.push(same("t8"));
    let point =
        json!({"kind": "check_same", "target": {"point": {"x": 10.0, "y": 10.0}}, "from": "total"});
    let extra = json!({"kind": "check_same", "target": {"text": "Total"}, "from": "total", "equals": "€24.99"});
    let blank = json!({"kind": "check_same", "target": {"text": "Total"}, "from": " "});
    let unnamed = json!({"kind": "check_same", "target": {"text": "Total"}});
    let cases: Vec<(Vec<Value>, &str)> = vec![
        (
            vec![tap.clone(), same("total")],
            "step 2: `from` \"total\" names no earlier `check` of this batch with `as`. No step ran.",
        ),
        (
            vec![tap.clone(), same("later"), check("later")],
            "step 2: `from` \"later\" names step 3, which comes after this one, and a `check_same` reads a step before it. No step ran.",
        ),
        (
            vec![tap.clone(), check("total"), check("total"), same("total")],
            "step 3: `as` \"total\" names step 2 of this batch too, and a `check_same` reads one reading. No step ran.",
        ),
        (
            vec![tap.clone(), check("total"), point],
            "step 3: a check_same reads an element, so its target is a text, an id or a ref, not a point. No step ran.",
        ),
        (
            vec![tap.clone(), check("total"), extra],
            "step 3: a check_same step takes only `target` and `from`, not `equals`. No step ran.",
        ),
        (
            vec![tap.clone(), check("total"), blank],
            "step 3: a check_same step's `from` is the `as` of an earlier `check` of this batch, and is not empty. No step ran.",
        ),
        (
            vec![tap.clone(), check("total"), unnamed],
            "step 3: the check_same step is malformed: missing field `from`. No step ran.",
        ),
        (
            over_limit,
            "step 19: a batch holds at most 8 readings for `check_same`, and this one holds another. No step ran.",
        ),
    ];
    for (steps, said) in cases {
        let e = err(&d, "default", "batch", batch(json!(steps))).await;
        assert_eq!(e.code, -32602, "{e:?}");
        assert!(e.message.contains(said), "{said:?} not in {:?}", e.message);
        assert!(fake.calls().is_empty(), "{:?}", fake.calls());
        assert_eq!(fake.tree_reads(), 0, "{:?}", fake.calls());
    }
}

fn list_tree(labels: &[&str]) -> RawTree {
    let mut nodes = vec![
        r#"{"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,800],"f":"vVe"}"#
            .to_string(),
        r#"{"p":0,"w":1,"cls":"androidx.recyclerview.widget.RecyclerView","b":[0,100,360,700],"f":"vVeS","a":["scroll_down"],"coll":{"rows":1000,"cols":1}}"#
            .to_string(),
    ];
    for (i, l) in labels.iter().enumerate() {
        let top = 100 + 50 * i as i32;
        nodes.push(format!(
            r#"{{"p":1,"w":1,"cls":"android.widget.TextView","text":"{l}","b":[0,{top},360,{}],"f":"vVe"}}"#,
            top + 50
        ));
    }
    let json = format!(
        r#"{{"windows":[{{"id":1,"type":"application","package":"com.example","bounds":[0,0,360,800]}}],"nodes":[{}]}}"#,
        nodes.join(",")
    );
    RawTree::from_android_json(&json, 1.0).unwrap()
}

fn list_page(labels: &[&str], more: bool) -> RawTree {
    let actions = if more { r#"["scroll_down"]"# } else { "[]" };
    let mut nodes = vec![
        r#"{"p":-1,"w":1,"cls":"android.widget.FrameLayout","b":[0,0,360,800],"f":"vVe"}"#
            .to_string(),
        format!(
            r#"{{"p":0,"w":1,"cls":"androidx.recyclerview.widget.RecyclerView","b":[0,100,360,700],"f":"vVeS","a":{actions}}}"#
        ),
    ];
    for (i, l) in labels.iter().enumerate() {
        let top = 100 + 50 * i as i32;
        nodes.push(format!(
            r#"{{"p":1,"w":1,"cls":"android.widget.TextView","text":"{l}","b":[0,{top},360,{}],"f":"vVe"}}"#,
            top + 50
        ));
    }
    let json = format!(
        r#"{{"windows":[{{"id":1,"type":"application","package":"com.example","bounds":[0,0,360,800]}}],"nodes":[{}]}}"#,
        nodes.join(",")
    );
    RawTree::from_android_json(&json, 1.0).unwrap()
}

fn rows(r: &Value) -> Vec<&str> {
    r["rows"]
        .as_array()
        .map(|rows| rows.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// Issue #52: two scrolls in a batch showed 11 of the 17 rows two single scrolls showed, since a batch answers with
/// one diff. A scroll that collects answers with every row it passed.
#[tokio::test(start_paused = true)]
async fn a_scroll_that_collects_returns_each_row_once_in_order_and_stops_where_the_list_ends() {
    let (source, fake) = FakeSource::with(vec![
        list_page(&["Row 0", "Row 1", "Row 2"], true),
        list_page(&["Row 2", "Row 3", "Row 4"], true),
        list_page(&["Row 4", "Row 5"], false),
    ]);
    let (d, _home) = daemon(source);
    let r = ok(&d, "default", "act", scroll(json!({"collect": 60}))).await;
    assert_eq!(
        rows(&r),
        [
            "cell \"Row 0\"",
            "cell \"Row 1\"",
            "cell \"Row 2\"",
            "cell \"Row 3\"",
            "cell \"Row 4\"",
            "cell \"Row 5\""
        ]
    );
    assert_eq!(
        r["summary"],
        "collected 6 rows in 2 scrolls down: the list ended"
    );
    assert_eq!(fake.calls().len(), 2, "{:?}", fake.calls());
    let seen = r["observation"]["text"].as_str().unwrap();
    assert!(seen.contains("\"Row 5\""), "the screen it ended on: {seen}");
}

fn scroll(extra: Value) -> Value {
    let mut action = json!({"kind": "scroll", "direction": "down"});
    for (k, v) in extra.as_object().unwrap() {
        action[k] = v.clone();
    }
    json!({"action": action})
}

#[tokio::test(start_paused = true)]
async fn scroll_until_stops_when_the_text_shows_and_reports_its_ref() {
    let (source, fake) = FakeSource::with(vec![
        list_tree(&["Row 0", "Row 5"]),
        list_tree(&["Row 5", "Row 6"]),
        list_tree(&["Row 6", "Row 10"]),
    ]);
    let (d, _home) = daemon(source);
    let r = ok(
        &d,
        "default",
        "act",
        scroll(json!({"until": {"text": "Row 10"}})),
    )
    .await;
    let summary = r["summary"].as_str().unwrap();
    assert!(
        summary.contains("2 times") && summary.contains("Row 10"),
        "{summary}"
    );
    assert_eq!(fake.calls().len(), 2);
}

fn act_with(action: Value) -> Value {
    json!({"action": action})
}

fn installed() -> (Arc<FakeSource>, Arc<FakeDevice>) {
    let (source, fake) = FakeSource::with(vec![
        list_tree(&["Row 0"]),
        list_tree(&["Calculator", "7", "8"]),
    ]);
    fake.install(&[
        ("dev.phonedriver.testbed", "phonedriver testbed"),
        ("com.android.calculator2", "Calculator"),
        ("com.android.settings", "Settings"),
    ]);
    (source, fake)
}

#[tokio::test(start_paused = true)]
async fn launch_by_name_in_any_case_or_by_package_foregrounds_the_app_and_returns_a_full_snapshot()
{
    for app in [
        "phonedriver testbed",
        "PHONEDRIVER TESTBED",
        "dev.phonedriver.testbed",
    ] {
        let (source, fake) = installed();
        let (d, _home) = daemon(source);
        ok(&d, "default", "snapshot", json!({})).await;
        let r = ok(
            &d,
            "default",
            "act",
            act_with(json!({"kind": "launch", "app": app})),
        )
        .await;
        assert_eq!(r["observation"]["kind"], "full", "{app}: {r}");
        assert!(
            fake.calls()
                .contains(&Call::Launch(AppId("dev.phonedriver.testbed".into()))),
            "{app}: {:?}",
            fake.calls()
        );
    }
}

/// An app that crashed at start left the agent reading "still starting, or it quit at start" and launching it again; its
/// crash log says which.
#[tokio::test(start_paused = true)]
async fn a_launch_whose_app_crashed_at_start_says_so_with_the_crash() {
    let (source, fake) = installed();
    fake.launch(&AppId("com.launcher".into()), false)
        .await
        .unwrap();
    fake.set_quits_at_launch(true);
    fake.answer_logs(phonedriver_core::device::LogReply {
        text: String::new(),
        crash: Some("java.lang.IllegalStateException: no config".into()),
        pid: None,
    });
    let (d, _home) = daemon(source);
    let r = ok(
        &d,
        "default",
        "act",
        act_with(json!({"kind": "launch", "app": "Calculator"})),
    )
    .await;
    let summary = r["summary"].as_str().unwrap();
    assert!(summary.contains("crashed at start"), "{summary}");
    assert!(!summary.contains("still starting"), "{summary}");
    assert_eq!(
        r["crashed"]["what"], "java.lang.IllegalStateException: no config",
        "{r}"
    );
}

#[cfg(unix)]
fn fake_png() -> phonedriver_core::device::Image {
    let (w, h) = (360usize, 800usize);
    let frame = phonedriver_video::frame_store::Frame::from_i420(
        w as u32,
        h as u32,
        vec![128; w * h],
        vec![128; w * h / 4],
        vec![128; w * h / 4],
    );
    phonedriver_core::device::Image {
        width: w as u32,
        height: h as u32,
        format: phonedriver_core::device::ImageFormat::Png,
        bytes: phonedriver_video::image::encode_png(&frame, 1.0).unwrap(),
    }
}

#[tokio::test(start_paused = true)]
async fn clipboard_sets_and_reads_the_device_clipboard_and_the_trace_keeps_neither() {
    let (source, _) = FakeSource::with(vec![]);
    let (d, home) = daemon(source);
    let r = ok(&d, "default", "clipboard", json!({"set": "clip-secret-1"})).await;
    assert_eq!(r, json!({}));
    let r = ok(&d, "default", "clipboard", json!({})).await;
    assert_eq!(r["text"], "clip-secret-1");
    assert!(!trace_text(home.path()).contains("clip-secret-1"));
}

fn screen(on: bool, locked: bool, secure: bool) -> phonedriver_core::device::ScreenState {
    phonedriver_core::device::ScreenState {
        on,
        locked,
        secure,
        focused: true,
        assumed: false,
    }
}

#[tokio::test(start_paused = true)]
async fn a_pin_keyguard_fails_needs_user_unlock_and_sends_no_input() {
    let (source, fake) = FakeSource::with(vec![tree(&["One"])]);
    fake.set_screen(screen(false, true, true));
    let (d, _home) = daemon(source);
    let e = err(&d, "default", "act", tap_point(10.0, 10.0)).await;
    assert_eq!(e.code, -32005, "{e:?}");
    assert_eq!(e.data["action"]["kind"], "unlock_device", "{e:?}");
    assert_eq!(fake.calls(), vec![Call::Wake]);
}

fn batch(steps: Value) -> Value {
    json!({"steps": steps})
}

#[tokio::test(start_paused = true)]
async fn a_batch_runs_its_steps_in_order_and_answers_with_one_diff_from_where_the_agent_last_looked()
 {
    let (source, fake) = FakeSource::with(vec![
        tree(&["One", "Two", "Three"]),
        tree(&["One", "Two", "Three"]),
        tree(&["One", "Two", "Three!"]),
    ]);
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let r = ok(
        &d,
        "default",
        "batch",
        batch(json!([
            {"kind": "tap", "target": {"point": {"x": 10.0, "y": 10.0}}},
            {"kind": "tap", "target": {"point": {"x": 20.0, "y": 20.0}}},
        ])),
    )
    .await;
    assert_eq!(r["ok"], true, "{r}");
    let steps = r["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert!(
        steps[0]["summary"]
            .as_str()
            .unwrap()
            .starts_with("tapped at 10,10")
    );
    assert!(
        steps[1]["summary"]
            .as_str()
            .unwrap()
            .starts_with("tapped at 20,20")
    );
    assert_eq!(r["observation"]["kind"], "diff");
    assert_eq!(
        r["observation"]["text"],
        "- @e3
+ @e4 button \"Three!\""
    );
    let taps = fake
        .calls()
        .iter()
        .filter(|c| matches!(c, Call::Gesture(_)))
        .count();
    assert_eq!(taps, 2);
}

async fn typed_then_tapped(shown: &'static str, typed: &str) -> (Value, usize) {
    let (source, fake) = FakeSource::polled(vec![field_tree("", false)]);
    fake.on_text(move |_| Some(vec![field_tree(shown, false)]));
    let (d, _home) = daemon(source);
    ok(&d, "default", "snapshot", json!({})).await;
    let r = ok(
        &d,
        "default",
        "batch",
        batch(json!([
            {"kind": "type", "text": typed, "into": {"ref": "e1"}},
            {"kind": "tap", "target": {"point": {"x": 10.0, "y": 300.0}}},
        ])),
    )
    .await;
    let taps = fake
        .calls()
        .iter()
        .filter(|c| matches!(c, Call::Gesture(_)))
        .count();
    (r, taps)
}

#[tokio::test(start_paused = true)]
async fn a_batch_stops_before_the_next_step_when_a_field_shows_other_text_than_typed() {
    let (r, taps) = typed_then_tapped("5551299", "5551234").await;
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["failed"]["step"], 2, "{r}");
    let message = r["failed"]["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("step 1") && message.contains("5551299"),
        "{message}"
    );
    assert_eq!(
        taps, 1,
        "only the focus tap of step 1, not step 2's tap: {r}"
    );
}

#[tokio::test]
async fn a_batch_with_a_malformed_step_runs_nothing_and_names_the_step() {
    let (source, fake) = FakeSource::with(vec![tree(&["One"])]);
    let (d, _home) = daemon(source);
    let e = err(
        &d,
        "default",
        "batch",
        batch(json!([
            {"kind": "tap", "target": {"point": {"x": 10.0, "y": 10.0}}},
            {"kind": "teleport"},
        ])),
    )
    .await;
    assert_eq!(e.code, -32602);
    assert!(e.message.contains("step 2"), "{}", e.message);
    assert!(fake.calls().is_empty());
    let e = err(&d, "default", "batch", batch(json!([]))).await;
    assert_eq!(e.code, -32602);
}

#[tokio::test]
async fn a_closed_mcp_connection_drops_its_sessions_state_and_a_closed_cli_connection_keeps_it() {
    for (client, kept) in [("mcp", false), ("cli", true)] {
        let (source, _) = FakeSource::with(vec![tree(&["One"])]);
        let (d, home) = daemon(source);
        let path = local_socket(home.path(), "d.sock");
        tokio::spawn(d.clone().serve(path.clone()));
        wait_for_socket(&path).await;
        let stream = phonedriver::daemon::socket::connect(&path).await.unwrap();
        let (read, mut write) = tokio::io::split(stream);
        let mut replies = BufReader::new(read).lines();
        let hello = json!({"client": client, "version": env!("CARGO_PKG_VERSION")});
        for (method, mut params) in [("hello", hello), ("act", tap_point(10.0, 10.0))] {
            params["session"] = "s".into();
            let req = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
            write
                .write_all(format!("{req}\n").as_bytes())
                .await
                .unwrap();
            let reply: Value =
                serde_json::from_str(&replies.next_line().await.unwrap().unwrap()).unwrap();
            assert!(reply.get("result").is_some(), "{method}: {reply}");
        }
        drop((write, replies));
        for _ in 0..200 {
            let listed = ok(&d, "other", "devices", json!({})).await;
            if kept || listed[0]["leased_by"].is_null() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let traces_of_s = || {
            crate::fakes::trace_events(home.path())
                .iter()
                .filter(|e| e["session"] == json!("s"))
                .count()
        };
        let mut saved = ok(&d, "s", "journal", json!({})).await;
        for _ in 0..200 {
            if saved["steps"].as_array().unwrap().len() == usize::from(kept) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
            saved = ok(&d, "s", "journal", json!({})).await;
        }
        assert_eq!(saved["steps"].as_array().unwrap().len(), usize::from(kept));
        let traces = traces_of_s();
        assert_eq!(traces, 3, "{client}");
    }
}

/// Both SDKs are held to `packaging/sdk/wire.json` by their own tests; this holds the daemon to it. A call may fail
/// on the fake phone, but never because the method or a parameter is not one the daemon takes.
#[tokio::test(start_paused = true)]
async fn the_daemon_takes_every_request_the_sdks_send() {
    let spec: Value =
        serde_json::from_str(include_str!("../../../packaging/sdk/wire.json")).unwrap();
    let (source, _fake) = FakeSource::with(vec![receipt("€24.99")]);
    let (d, _home) = daemon(source);
    ok(&d, "sdk", "snapshot", json!({"elements": true})).await;
    let cwd = std::env::current_dir().unwrap();
    let cwd = cwd.to_str().unwrap();
    let mut refused = Vec::new();
    for case in spec["cases"].as_array().unwrap() {
        for send in case["sends"].as_array().unwrap() {
            let method = send[0].as_str().unwrap();
            let params: Value = serde_json::from_str(&send[1].to_string().replace(
                "$CWD",
                &serde_json::to_string(cwd).unwrap().replace('"', ""),
            ))
            .unwrap();
            if let Err(e) = d.call("sdk", method, params.clone()).await
                && matches!(e.code, -32601 | -32602)
            {
                refused.push(format!("{method} {params}: {}", e.message));
            }
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}
