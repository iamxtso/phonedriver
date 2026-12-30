use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use base64::Engine;
use phonedriver::daemon::rpc::RpcError;
use phonedriver::daemon::{Config, Daemon, DeviceSource, Listed};
use phonedriver_core::device::{Device, DeviceCore};
use phonedriver_core::error::{DeviceSummary, Error};
use phonedriver_core::frame::{CapturedFrame, Frame};
use phonedriver_core::motion::Picture;
use phonedriver_core::raw::RawTree;
use phonedriver_core::testing::FakeDevice;
use serde_json::{Value, json};
use sha2::Digest;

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

struct FakeSource(Mutex<Vec<Arc<FakeDevice>>>);

#[async_trait]
impl DeviceSource for FakeSource {
    async fn list(&self) -> Result<Vec<Listed>, Error> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|d| {
                let info = d.info();
                Listed {
                    id: info.id.to_string(),
                    model: info.model.clone(),
                    os: Some(info.os.clone()),
                    tier: "fake".into(),
                    capabilities: info.capabilities,
                }
            })
            .collect())
    }
    async fn connect(&self, id: &str) -> Result<Arc<dyn Device>, Error> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .find(|d| d.info().id == id)
            .map(|d| d.clone() as Arc<dyn Device>)
            .ok_or(Error::NoDevice {
                requested: None,
                connected: vec![],
                unasked: vec![],
                off: vec![],
            })
    }
    async fn off(&self) -> Vec<DeviceSummary> {
        vec![]
    }
}

fn daemon(fake: FakeDevice) -> (Arc<Daemon>, Arc<FakeDevice>, tempfile::TempDir) {
    let fake = Arc::new(fake);
    let home = tempfile::tempdir().unwrap();
    let d = Daemon::new(
        Arc::new(FakeSource(Mutex::new(vec![fake.clone()]))),
        Config {
            home: phonedriver_core::home::Roots::isolated(home.path()),
        },
    );
    (d, fake, home)
}

fn captured(seq: u64, level: u8) -> CapturedFrame {
    let frame = Arc::new(Frame {
        seq,
        width: 8,
        height: 8,
        y: vec![level; 64],
        u: vec![128; 16],
        v: vec![128; 16],
        turns: 0,
    });
    let thumb = Arc::new(Picture {
        cols: 4,
        rows: 4,
        sample_pt: 4.0,
        luma: vec![level; 16],
    });
    CapturedFrame {
        frame,
        thumb,
        frame_ref: phonedriver_core::device::FrameRef {
            seq,
            shown_by: Some(Instant::now() - Duration::from_secs(10)),
            device_us: None,
            changed_area_pt2: 0.0,
            changed_box: None,
        },
    }
}

fn evidence_id(reply: &Value) -> String {
    reply["evidence_id"]
        .as_str()
        .expect("act replied with evidence_id")
        .to_string()
}

async fn act(d: &Daemon, session: &str, params: Value) -> Result<Value, RpcError> {
    d.call(session, "act", params).await
}

#[tokio::test]
async fn act_without_evidence_has_no_receipt_and_the_same_reply_shape() {
    let (d, _fake, _home) = daemon(FakeDevice::new(vec![tree(&["One"])]));
    let reply = act(
        &d,
        "default",
        json!({"action": {"kind": "tap", "target": {"point": {"x": 10.0, "y": 120.0}}}}),
    )
    .await
    .unwrap();
    assert!(reply.get("evidence_id").is_none(), "{reply}");
}

#[tokio::test]
async fn act_with_evidence_mints_a_receipt_that_resolves_to_a_ready_picture() {
    let (d, fake, _home) = daemon(FakeDevice::new(vec![tree(&["One"])]));
    fake.set_captured(captured(1, 100));
    let fake2 = fake.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        fake2.set_tree(tree(&["One", "Two"]));
    });
    let reply = act(
        &d,
        "default",
        json!({
            "action": {"kind": "tap", "target": {"point": {"x": 10.0, "y": 120.0}}},
            "evidence": true,
        }),
    )
    .await
    .unwrap();
    let id = evidence_id(&reply);
    fake.set_captured(captured(2, 200));
    let result: Value = d
        .call(
            "default",
            "evidence",
            json!({"evidence_id": id, "wait_ms": 10_000}),
        )
        .await
        .unwrap();
    assert_eq!(result["action"]["kind"], "tap");
    assert_eq!(result["action"]["ok"], true);
    let pics = result["pictures"].as_array().unwrap();
    assert_eq!(pics.len(), 1, "{result}");
    assert_eq!(pics[0]["state"], "ready", "{result}");
    assert_eq!(pics[0]["before"]["width"], 8);
    assert_eq!(pics[0]["before"]["height"], 8);
    let after_sha = pics[0]["after"]["sha256"].as_str().unwrap().to_string();
    assert_ne!(
        after_sha,
        pics[0]["before"]["sha256"].as_str().unwrap(),
        "the delayed replacement did not land: {result}"
    );
    let image: Value = d
        .call(
            "default",
            "evidence_image",
            json!({"evidence_id": id, "index": 0, "side": "after"}),
        )
        .await
        .unwrap();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(image["data_b64"].as_str().unwrap())
        .unwrap();
    let sha: String = sha2::Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(sha, after_sha);
}

#[tokio::test]
async fn act_with_evidence_on_a_failure_carries_the_receipt_in_error_data() {
    let (d, _fake, _home) = daemon(FakeDevice::new(vec![tree(&["One"])]));
    let err = act(
        &d,
        "default",
        json!({
            "action": {"kind": "tap", "target": {"ref": "@e99"}},
            "evidence": true,
        }),
    )
    .await
    .expect_err("tap fails");
    let id = err.data["evidence_id"]
        .as_str()
        .expect("error data carries evidence_id")
        .to_string();
    let result: Value = d
        .call("default", "evidence", json!({"evidence_id": id}))
        .await
        .unwrap();
    assert_eq!(result["action"]["ok"], false);
    assert_eq!(result["device"], "fake:1");
}

#[tokio::test]
async fn a_secret_action_is_withheld_and_yields_no_image() {
    let (d, _fake, _home) = daemon(FakeDevice::new(vec![
        crate::fakes::field_tree("", false),
        crate::fakes::field_tree("hunter2", false),
    ]));
    let reply = act(
        &d,
        "default",
        json!({
            "action": {"kind": "type", "text": "hunter2", "secret": true, "into": {"ref": "e1"}},
            "evidence": true,
        }),
    )
    .await;
    let reply = match reply {
        Ok(r) => r,
        Err(e) => {
            let id = e.data["evidence_id"]
                .as_str()
                .expect("recorded error has id");
            let result: Value = d
                .call("default", "evidence", json!({"evidence_id": id}))
                .await
                .unwrap();
            assert_eq!(result["pictures"][0]["state"], "withheld");
            return;
        }
    };
    let id = evidence_id(&reply);
    let result: Value = d
        .call("default", "evidence", json!({"evidence_id": id}))
        .await
        .unwrap();
    assert_eq!(result["pictures"][0]["state"], "withheld");
    let err = d
        .call(
            "default",
            "evidence_image",
            json!({"evidence_id": id, "index": 0, "side": "before"}),
        )
        .await
        .expect_err("withheld");
    assert_eq!(err.code, phonedriver::daemon::rpc::INVALID_PARAMS);
}

#[tokio::test]
async fn a_persisted_unfinished_marker_never_serves_the_old_pair() {
    let (d, fake, home) = daemon(FakeDevice::new(vec![tree(&["One"])]));
    fake.set_captured(captured(1, 100));
    fake.set_tree(tree(&["One", "Two"]));
    let reply = act(
        &d,
        "default",
        json!({
            "action": {"kind": "tap", "target": {"point": {"x": 10.0, "y": 120.0}}},
            "evidence": true,
        }),
    )
    .await
    .unwrap();
    let id = evidence_id(&reply);
    fake.set_captured(captured(2, 200));
    let ready = d
        .call(
            "default",
            "evidence",
            json!({"evidence_id": id, "wait_ms": 10_000}),
        )
        .await
        .unwrap();
    assert_eq!(ready["pictures"][0]["state"], "ready", "{ready}");
    let row: i64 = id.split('.').next().unwrap().parse().unwrap();
    let event = phonedriver_core::store::event_by_id(home.path(), row).unwrap();
    let mark = event.extra.unwrap()["evidence"].clone();
    let picture_session = mark["picture_session"].as_str().unwrap();
    let n = mark["n"].as_i64().unwrap();
    phonedriver_core::store::finish_evidence(home.path(), picture_session, n, "pending").unwrap();
    let cold = d
        .call("default", "evidence", json!({"evidence_id": id}))
        .await
        .unwrap();
    assert_eq!(cold["pictures"][0]["state"], "unavailable");
    assert_eq!(cold["pictures"][0]["reason"], "interrupted");
    let err = d
        .call(
            "default",
            "evidence_image",
            json!({"evidence_id": id, "index": 0, "side": "after"}),
        )
        .await
        .expect_err("unfinished pair is not served");
    assert_eq!(err.code, phonedriver::daemon::rpc::INVALID_PARAMS);
}

#[tokio::test]
async fn a_wrong_or_malformed_evidence_id_never_resolves() {
    let (d, fake, _home) = daemon(FakeDevice::new(vec![tree(&["One"])]));
    fake.set_captured(captured(1, 100));
    let reply = act(
        &d,
        "default",
        json!({
            "action": {"kind": "tap", "target": {"point": {"x": 10.0, "y": 120.0}}},
            "evidence": true,
        }),
    )
    .await
    .unwrap();
    let id = evidence_id(&reply);
    let (row, nonce) = id.split_once('.').unwrap();
    let wrong = format!("{row}.{}", "0".repeat(32));
    assert_ne!(wrong, id);
    for bad in [
        wrong,
        "not-an-id".to_string(),
        format!("{row}.{}", &nonce[..31]),
        format!("{}.{}", 0, nonce),
    ] {
        let err = d
            .call("default", "evidence", json!({"evidence_id": bad}))
            .await
            .expect_err("refused");
        assert_eq!(err.code, phonedriver::daemon::rpc::INVALID_PARAMS);
    }
}

#[tokio::test]
async fn evidence_without_a_frame_has_no_pictures_and_no_pending_state() {
    let (d, _fake, _home) = daemon(FakeDevice::new(vec![tree(&["One"])]));
    let reply = act(
        &d,
        "default",
        json!({
            "action": {"kind": "tap", "target": {"point": {"x": 10.0, "y": 120.0}}},
            "evidence": true,
        }),
    )
    .await
    .unwrap();
    let id = evidence_id(&reply);
    let result: Value = d
        .call("default", "evidence", json!({"evidence_id": id}))
        .await
        .unwrap();
    assert_eq!(result["pictures"], json!([]));
    let err = d
        .call(
            "default",
            "evidence_image",
            json!({"evidence_id": id, "index": 0, "side": "before"}),
        )
        .await
        .expect_err("there is no picture");
    assert_eq!(err.code, phonedriver::daemon::rpc::INVALID_PARAMS);
}

#[test]
fn sealing_evidence_waits_for_a_concurrent_writer_instead_of_failing_on_the_lock() {
    let home = tempfile::tempdir().unwrap();
    phonedriver_core::store::open(home.path()).unwrap();
    let writer = phonedriver_core::store::open(home.path()).unwrap();
    writer
        .execute(
            "INSERT INTO events(t_ms, method, params, ok, summary, ms, extra) VALUES (1, 'act', '{}', 1, '', 0, ?1)",
            [r#"{"evidence":{"picture_session":"ps","n":1,"state":"pending"}}"#],
        )
        .unwrap();
    let row: i64 = writer
        .query_row("SELECT id FROM events LIMIT 1", [], |r| r.get(0))
        .unwrap();
    writer.execute_batch("BEGIN IMMEDIATE").unwrap();
    writer
        .execute("UPDATE events SET summary = 'held'", [])
        .unwrap();
    let path = home.path().to_path_buf();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        writer.execute_batch("COMMIT").unwrap();
    });
    let result = phonedriver_core::store::finish_evidence(&path, "ps", 1, "sealed");
    release.join().unwrap();
    result.unwrap();
    let event = phonedriver_core::store::event_by_id(&path, row).unwrap();
    assert_eq!(event.extra.unwrap()["evidence"]["state"], "sealed");
}
