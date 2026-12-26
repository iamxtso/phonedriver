//! The value each setting had before phonedriver first wrote it, kept in `settings_before` (decision D1444).

use std::collections::BTreeMap;

use phonedriver_core::home;
use phonedriver_core::store;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Original {
    pub was: String,
    pub set: String,
}

pub type Originals = BTreeMap<String, Original>;

pub fn read(home: &(impl home::Home + ?Sized), device: &str) -> Result<Originals, String> {
    let rows = store::settings_get(home, device)
        .map_err(|e| format!("cannot read setting records from {e}"))?;
    let mut out = Originals::new();
    for (key, was, set) in rows {
        out.insert(key, Original { was, set });
    }
    Ok(out)
}

pub fn write(
    home: &(impl home::Home + ?Sized),
    device: &str,
    all: &Originals,
) -> Result<(), String> {
    let items: Vec<(String, String, String)> = all
        .iter()
        .map(|(key, o)| (key.clone(), o.was.clone(), o.set.clone()))
        .collect();
    store::settings_replace(home, device, &items)
        .map_err(|e| format!("cannot write setting records to {e}"))
}
