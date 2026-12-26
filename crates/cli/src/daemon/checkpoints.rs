//! Saved moments of a device: metadata and app data in `store.db` (decision D1444).

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use phonedriver_core::error::Error;
use phonedriver_core::home;
use phonedriver_core::store;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Meta {
    pub name: String,
    pub kind: String,
    pub app: Option<String>,
    pub app_name: Option<String>,
    pub at_ms: u64,
    pub bytes: u64,
}

fn key(device: &str) -> String {
    device
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn from_store(meta: store::CheckpointMeta) -> Meta {
    Meta {
        name: meta.name,
        kind: meta.kind,
        app: meta.app,
        app_name: meta.app_name,
        at_ms: meta.at_ms,
        bytes: meta.bytes,
    }
}

pub fn location(home: &(impl home::Home + ?Sized), device: &str, name: &str) -> String {
    format!(
        "{} (checkpoints table, device {}, name {})",
        home::store_db(home).display(),
        device,
        name
    )
}

pub fn snapshot_name(name: &str) -> String {
    format!("pd-{name}")
}

pub fn staging(home: &(impl home::Home + ?Sized), device: &str, name: &str) -> PathBuf {
    home::tmp_dir(home).join(format!("checkpoint-{}-{}.new", key(device), key(name)))
}

pub fn valid(name: &str) -> Result<(), Error> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if !ok || matches!(name, "list" | "rm") {
        return Err(Error::Refused {
            detail: format!(
                "\"{name}\" cannot name a checkpoint: use up to 64 letters, digits, `-`, `_` or `.`, and not `list` or `rm`"
            ),
        });
    }
    Ok(())
}

pub fn read(home: &(impl home::Home + ?Sized), device: &str, name: &str) -> Option<Meta> {
    store::checkpoint_get(home, device, name)
        .ok()
        .flatten()
        .map(from_store)
}

pub fn list(home: &(impl home::Home + ?Sized), device: &str) -> Vec<Meta> {
    store::checkpoint_list(home, device)
        .unwrap_or_default()
        .into_iter()
        .map(from_store)
        .collect()
}

pub fn remove(home: &(impl home::Home + ?Sized), device: &str, name: &str) -> bool {
    store::checkpoint_remove(home, device, name).unwrap_or(false)
}

pub fn commit(home: &(impl home::Home + ?Sized), device: &str, meta: &Meta) -> Result<(), Error> {
    let staged = staging(home, device, &meta.name);
    let data_dir = staged.join("data");
    let data = (meta.kind == "app" && data_dir.is_dir()).then_some(data_dir.as_path());
    let stored = store::CheckpointMeta {
        name: meta.name.clone(),
        kind: meta.kind.clone(),
        app: meta.app.clone(),
        app_name: meta.app_name.clone(),
        at_ms: meta.at_ms,
        bytes: meta.bytes,
    };
    let result = store::checkpoint_save(home, device, &stored, data);
    let _ = std::fs::remove_dir_all(&staged);
    result.map_err(|e| Error::Transport {
        detail: format!("cannot keep the checkpoint {}: {e}", meta.name),
    })
}

pub fn materialize(
    home: &(impl home::Home + ?Sized),
    device: &str,
    name: &str,
) -> Result<PathBuf, Error> {
    let dir = home::tmp_dir(home).join(format!("checkpoint-restore-{}", ulid::Ulid::generate()));
    let dest = dir.join("data");
    store::checkpoint_materialize(home, device, name, &dest).map_err(|e| Error::Transport {
        detail: format!(
            "cannot read checkpoint \"{name}\" from {}: {e}",
            home::store_db(home).display()
        ),
    })?;
    Ok(dest)
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn age(at_ms: u64) -> String {
    let secs = now_ms().saturating_sub(at_ms) / 1000;
    let (n, unit) = match secs {
        0..=59 => return "just now".into(),
        60..=3599 => (secs / 60, "minute"),
        3600..=86399 => (secs / 3600, "hour"),
        _ => (secs / 86400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

pub fn size(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{} KB", bytes / 1024),
        _ => format!("{} MB", bytes / 1_048_576),
    }
}

pub fn seconds(took: Duration) -> String {
    format!("{:.1} s", took.as_secs_f64())
}

impl super::Daemon {
    pub(super) fn keeps_device_state(
        &self,
        device: &str,
        p: &crate::wire::CheckpointParams,
    ) -> bool {
        p.action == "rm"
            && p.name
                .as_deref()
                .and_then(|name| read(&self.home, device, name))
                .is_some_and(|m| m.kind == "device")
    }

    pub(super) fn checkpoints_of(
        &self,
        device: &str,
        p: &crate::wire::CheckpointParams,
    ) -> Result<serde_json::Value, Error> {
        if p.action == "list" {
            let saved: Vec<serde_json::Value> = list(&self.home, device)
                .into_iter()
                .map(|m| {
                    serde_json::json!({
                        "name": m.name, "kind": m.kind,
                        "app": m.app_name.or(m.app).unwrap_or_else(|| "the whole device".into()),
                        "saved": age(m.at_ms), "bytes": m.bytes, "size": size(m.bytes),
                    })
                })
                .collect();
            return Ok(serde_json::json!({"checkpoints": saved}));
        }
        let name = p.name.as_deref().ok_or_else(|| Error::Refused {
            detail: "checkpoint rm needs a name".into(),
        })?;
        valid(name)?;
        if !remove(&self.home, device, name) {
            return Err(Error::Refused {
                detail: format!(
                    "no checkpoint named \"{name}\" on {device} at {}. Run `phonedriver --device {device} checkpoint list` to see saved checkpoints.",
                    location(&self.home, device, name)
                ),
            });
        }
        Ok(serde_json::json!({"ok": true, "summary": format!("removed the checkpoint \"{name}\"")}))
    }
}
