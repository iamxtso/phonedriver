use std::io::Cursor;
use std::time::{Duration, Instant};

use base64::Engine;
use phonedriver_core::store;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::Daemon;
use super::rpc::RpcError;
use crate::wire::{EvidenceImageParams, EvidenceParams};

fn invalid(message: impl Into<String>) -> RpcError {
    RpcError::invalid_params(message)
}

fn parse_id(evidence_id: &str) -> Result<(i64, String), RpcError> {
    let Some((id, nonce)) = evidence_id.split_once('.') else {
        return Err(invalid("evidence_id is malformed"));
    };
    if id.is_empty()
        || !id.bytes().all(|b| b.is_ascii_digit())
        || nonce.len() != 32
        || !nonce.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(invalid("evidence_id is malformed"));
    }
    let id: i64 = id
        .parse()
        .map_err(|_| invalid("evidence_id is malformed"))?;
    if id <= 0 {
        return Err(invalid("evidence_id is malformed"));
    }
    Ok((id, nonce.to_string()))
}

struct Link {
    session: String,
    device: String,
    picture_session: String,
    n: i64,
    action: Value,
    state: String,
}

fn png_dims(bytes: &[u8]) -> Option<(u32, u32)> {
    let reader = png::Decoder::new(Cursor::new(bytes)).read_info().ok()?;
    let info = reader.info();
    Some((info.width, info.height))
}

fn sha_matches(bytes: &[u8], sha: &str) -> bool {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
        == sha
}

struct SideState {
    state: &'static str,
    reason: Option<&'static str>,
    dims: Option<(u32, u32)>,
}

fn side_state(
    home: &phonedriver_core::home::Roots,
    sha: Option<&str>,
    name: Option<&str>,
) -> SideState {
    let Some(_name) = name.filter(|n| !n.is_empty()) else {
        return SideState {
            state: "missing",
            reason: Some("no_capture"),
            dims: None,
        };
    };
    let Some(sha) = sha else {
        return SideState {
            state: "missing",
            reason: Some("no_blob"),
            dims: None,
        };
    };
    let Ok(bytes) = store::get_blob(home, sha) else {
        return SideState {
            state: "missing",
            reason: Some("blob_missing"),
            dims: None,
        };
    };
    if !sha_matches(&bytes, sha) {
        return SideState {
            state: "missing",
            reason: Some("corrupt"),
            dims: None,
        };
    }
    match png_dims(&bytes) {
        Some(dims) => SideState {
            state: "ready",
            reason: None,
            dims: Some(dims),
        },
        None => SideState {
            state: "missing",
            reason: Some("corrupt"),
            dims: None,
        },
    }
}

impl Daemon {
    fn link(&self, evidence_id: &str) -> Result<(store::EvidenceEvent, Link), RpcError> {
        let (id, nonce) = parse_id(evidence_id)?;
        let Some(event) = store::event_by_id(&self.home, id) else {
            return Err(invalid("unknown evidence_id"));
        };
        let ev = event
            .extra
            .as_ref()
            .and_then(|e| e.get("evidence"))
            .cloned();
        let Some(ev) = ev else {
            return Err(invalid("unknown evidence_id"));
        };
        if ev.get("nonce").and_then(Value::as_str) != Some(nonce.as_str()) {
            return Err(invalid("unknown evidence_id"));
        }
        let (Some(picture_session), Some(n), Some(action), Some(state)) = (
            ev.get("picture_session").and_then(Value::as_str),
            ev.get("n").and_then(Value::as_i64),
            ev.get("action"),
            ev.get("state").and_then(Value::as_str),
        ) else {
            return Err(invalid("unknown evidence_id"));
        };
        let (Some(session), Some(device)) = (event.session.clone(), event.device.clone()) else {
            return Err(invalid("unknown evidence_id"));
        };
        Ok((
            event,
            Link {
                session,
                device,
                picture_session: picture_session.to_string(),
                n,
                action: action.clone(),
                state: state.to_string(),
            },
        ))
    }

    fn picture_states(
        &self,
        event: &store::EvidenceEvent,
        row: Option<&store::ActionRow>,
        link: &Link,
    ) -> Value {
        let Some(row) = row else {
            return json!([{"state": "unavailable", "reason": "pruned"}]);
        };
        if event.session.as_deref() != Some(link.session.as_str())
            || event.device.as_deref() != Some(link.device.as_str())
            || row.session.as_deref() != Some(link.session.as_str())
            || row.device != link.device
        {
            return json!([{"state": "unavailable", "reason": "pruned"}]);
        }
        if row.withheld.is_some() {
            return json!([{"state": "withheld"}]);
        }
        if row.status == "unchanged" {
            return json!([{"state": "unchanged"}]);
        }
        if row.before_name.is_none() && row.after_name.is_none() {
            return json!([]);
        }
        match link.state.as_str() {
            "pending" if self.pictures.is_active(&link.picture_session, link.n) => {
                return json!([{"state": "pending"}]);
            }
            "pending" => return json!([{"state": "unavailable", "reason": "interrupted"}]),
            "write_failed" => return json!([{"state": "unavailable", "reason": "write_failed"}]),
            "sealed" => {}
            _ => return json!([{"state": "unavailable", "reason": "invalid_state"}]),
        }
        let before = side_state(
            &self.home,
            row.before_sha256.as_deref(),
            row.before_name.as_deref(),
        );
        let after = side_state(
            &self.home,
            row.after_sha256.as_deref(),
            row.after_name.as_deref(),
        );
        if before.state == "ready" && after.state == "ready" {
            return json!([{
                "state": "ready",
                "before": {"sha256": row.before_sha256, "width": before.dims.unwrap().0, "height": before.dims.unwrap().1},
                "after": {"sha256": row.after_sha256, "width": after.dims.unwrap().0, "height": after.dims.unwrap().1},
            }]);
        }
        let reason = if before.state != "ready" {
            before.reason.unwrap_or("no_capture")
        } else {
            after.reason.unwrap_or("no_capture")
        };
        json!([{"state": "unavailable", "reason": reason}])
    }

    fn pictures_of(
        &self,
        evidence_id: &str,
    ) -> Result<(store::EvidenceEvent, Link, Option<store::ActionRow>, Value), RpcError> {
        let read_pictures = |event: store::EvidenceEvent, link: Link| {
            let row = store::action_by_picture(
                &self.home,
                &link.picture_session,
                link.n,
                &link.session,
                &link.device,
            );
            let pictures = self.picture_states(&event, row.as_ref(), &link);
            (event, link, row, pictures)
        };
        let (event, link) = self.link(evidence_id)?;
        let first = read_pictures(event, link);
        if first.1.state == "pending"
            && first.3.get(0).and_then(|p| p["reason"].as_str()) == Some("interrupted")
        {
            let (event, link) = self.link(evidence_id)?;
            return Ok(read_pictures(event, link));
        }
        Ok(first)
    }

    pub async fn evidence(&self, params: EvidenceParams) -> Result<Value, RpcError> {
        let wait_ms = params.wait_ms.unwrap_or(0);
        if !(0..=30_000).contains(&wait_ms) {
            return Err(invalid("wait_ms must be an integer from 0 to 30000"));
        }
        let deadline = Instant::now() + Duration::from_millis(wait_ms as u64);
        loop {
            let (event, link, _row, pics) = self.pictures_of(&params.evidence_id)?;
            let pending = pics
                .get(0)
                .and_then(|p| p.get("state"))
                .and_then(Value::as_str)
                == Some("pending");
            if !pending || Instant::now() >= deadline {
                return Ok(json!({
                    "id": params.evidence_id,
                    "session": event.session,
                    "device": event.device,
                    "action": link.action,
                    "pictures": pics,
                }));
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    pub async fn evidence_image(&self, params: EvidenceImageParams) -> Result<Value, RpcError> {
        if params.index < 0 {
            return Err(invalid("index must be a nonnegative integer"));
        }
        if !matches!(params.side.as_str(), "before" | "after") {
            return Err(invalid("side must be \"before\" or \"after\""));
        }
        let (_event, _link, row, pictures) = self.pictures_of(&params.evidence_id)?;
        if params.index != 0
            || pictures
                .get(0)
                .and_then(|p| p.get("state"))
                .and_then(Value::as_str)
                != Some("ready")
        {
            return Err(invalid("picture is not ready"));
        }
        let Some(row) = row.as_ref() else {
            return Err(invalid("picture is not ready"));
        };
        let (sha, name) = if params.side == "before" {
            (row.before_sha256.as_deref(), row.before_name.as_deref())
        } else {
            (row.after_sha256.as_deref(), row.after_name.as_deref())
        };
        let Some(sha) = sha.filter(|_| name.is_some_and(|n| !n.is_empty())) else {
            return Err(invalid("picture is not ready"));
        };
        let bytes =
            store::get_blob(&self.home, sha).map_err(|_| invalid("picture is not ready"))?;
        if !sha_matches(&bytes, sha) || png_dims(&bytes).is_none() {
            return Err(invalid("picture is not ready"));
        }
        Ok(json!({
            "data_b64": base64::engine::general_purpose::STANDARD.encode(bytes),
        }))
    }
}
