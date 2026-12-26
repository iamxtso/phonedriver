//! What `demo on` changed on a device and when, kept in `demo_before` (decision D315, D1444).

use phonedriver_core::demo::Before;
use phonedriver_core::home;
use phonedriver_core::store;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dressing {
    pub device: String,
    pub on_at_ms: i64,
    pub was: Vec<Before>,
}

pub fn read(home: &(impl home::Home + ?Sized), device: &str) -> Result<Option<Dressing>, String> {
    match store::demo_get(home, device).map_err(|e| format!("cannot read demo record: {e}"))? {
        Some(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| format!("a demo record cannot be read: {e}. Run `phonedriver --device {device} demo off` to replace it.")),
        None => Ok(None),
    }
}

pub fn all(home: &(impl home::Home + ?Sized)) -> Vec<(String, Result<Dressing, String>)> {
    let mut out: Vec<_> = store::demo_all(home)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, text)| {
            let held = serde_json::from_str::<Dressing>(&text).map_err(|e| e.to_string());
            (name, held)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

pub fn write(
    home: &(impl home::Home + ?Sized),
    device: &str,
    dressing: Option<&Dressing>,
) -> Result<(), String> {
    match dressing {
        Some(d) => {
            let record =
                serde_json::to_string(d).map_err(|e| format!("cannot write demo record: {e}"))?;
            store::demo_set(home, device, Some(d.on_at_ms), Some(&record))
                .map_err(|e| format!("cannot write demo record: {e}"))
        }
        None => store::demo_set(home, device, None, None)
            .map_err(|e| format!("cannot write demo record: {e}")),
    }
}
