//! What `env` pinned on a device and what each value was, kept in `env_before` (decision D467, D1444).

use phonedriver_core::env::Pin;
use phonedriver_core::home;
use phonedriver_core::store;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub device: String,
    pub on_at_ms: i64,
    pub pins: Vec<Pin>,
    pub demo: bool,
    pub scoped: bool,
    pub daemon: u32,
}

pub fn read(home: &(impl home::Home + ?Sized), device: &str) -> Result<Option<Record>, String> {
    match store::env_get(home, device).map_err(|e| format!("cannot read env record: {e}"))? {
        Some(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| format!("an env record cannot be read: {e}. Run `phonedriver --device {device} env restore` to replace it.")),
        None => Ok(None),
    }
}

pub fn write(
    home: &(impl home::Home + ?Sized),
    device: &str,
    record: Option<&Record>,
) -> Result<(), String> {
    match record {
        Some(r) => {
            let text =
                serde_json::to_string(r).map_err(|e| format!("cannot write env record: {e}"))?;
            store::env_set(home, device, Some(&text))
                .map_err(|e| format!("cannot write env record: {e}"))
        }
        None => {
            store::env_set(home, device, None).map_err(|e| format!("cannot write env record: {e}"))
        }
    }
}
