//! `assert` on the command line (decision D380): the words of each assertion, its call to the daemon and the words a
//! saved step is described in.

use std::path::Path;

use base64::Engine;
use phonedriver_core::perf::Limits;
use serde_json::{Value, json};

use crate::client::Failure;
use crate::wire::Assertion;

/// The limits `assert perf` takes.
pub const LIMITS: &str = "`jank<=5` for the percent of janky frames, `slow_ui<=5` for the percent where the app's UI thread ran late, `worst_ms<=32`, `mem_mb<=250`, and on iOS `cpu<=50` for the percent of one core the app's processes use and `threads<=40`. An `=` reads as `<=`.";

/// The checks `assert storage` takes.
pub const CHECKS: &str =
    "`clean` for no change since the storage baseline, `max-added=N`, or `no-secrets`";

/// The conditions `replay --invariant` takes.
pub const INVARIANTS: &str = "`text:TEXT`, `no-text:TEXT`, `screen:TEXT`, `audit`, `net-clean`, `perf:LIMIT[,LIMIT]` or `storage:CHECK[,CHECK]`";

fn words_of<'a>(specs: &'a [&'a str]) -> impl Iterator<Item = &'a str> {
    specs
        .iter()
        .flat_map(|s| s.split([',', ' ']))
        .filter(|s| !s.is_empty())
}

fn perf_params(specs: &[&str]) -> Result<Value, String> {
    let mut limits = Limits::default();
    let mut any = false;
    for spec in words_of(specs) {
        let bad = || format!("assert perf takes {LIMITS}. `{spec}` is not valid.");
        let (key, value) = spec
            .split_once("<=")
            .or_else(|| spec.split_once('='))
            .ok_or_else(bad)?;
        let share = || {
            value
                .trim_end_matches('%')
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.0)
                .ok_or_else(bad)
        };
        let count = || value.parse::<u32>().map_err(|_| bad());
        let twice = match key {
            "jank" => limits.jank.replace(share()?).is_some(),
            "slow_ui" => limits.slow_ui.replace(share()?).is_some(),
            "worst_ms" => limits.worst_ms.replace(count()?).is_some(),
            "mem_mb" => limits.mem_mb.replace(count()?).is_some(),
            "cpu" => limits
                .cpu
                .replace(value.trim_end_matches('%').parse().map_err(|_| bad())?)
                .is_some(),
            "threads" => limits.threads.replace(count()?).is_some(),
            _ => return Err(bad()),
        };
        if twice {
            return Err(format!("assert perf has two limits on `{key}`"));
        }
        any = true;
    }
    if !any {
        return Err(format!(
            "assert perf needs at least one limit. It takes {LIMITS}."
        ));
    }
    serde_json::to_value(Assertion::Perf { limits }).map_err(|e| e.to_string())
}

fn storage_params(specs: &[&str]) -> Result<Value, String> {
    let (mut clean, mut max_added, mut no_secrets) = (false, None, false);
    for spec in words_of(specs) {
        let bad = || format!("assert storage takes {CHECKS}. `{spec}` is not valid.");
        match spec.split_once('=') {
            None if spec == "clean" => clean = true,
            None if spec == "no-secrets" => no_secrets = true,
            Some(("max-added", n)) => max_added = Some(n.parse::<u64>().map_err(|_| bad())?),
            _ => return Err(bad()),
        }
    }
    if !clean && max_added.is_none() && !no_secrets {
        return Err(format!("assert storage needs a check. It takes {CHECKS}."));
    }
    serde_json::to_value(Assertion::Storage {
        clean,
        max_added,
        no_secrets,
    })
    .map_err(|e| e.to_string())
}

/// A condition `replay --invariant` holds after every step.
#[derive(Debug, Clone)]
pub struct Invariant {
    pub spec: String,
    pub params: Value,
}

impl Invariant {
    pub fn is(&self, that: &str) -> bool {
        self.params["that"] == that
    }
}

pub fn invariant(spec: &str) -> Result<Invariant, String> {
    let (kind, rest) = spec.split_once(':').unwrap_or((spec, ""));
    let bad = || format!("`{spec}` is not an invariant. It takes {INVARIANTS}.");
    let params = match kind {
        "text" | "no-text" | "screen" if !rest.is_empty() => json!({"that": kind, "text": rest}),
        "audit" | "net-clean" if rest.is_empty() => json!({"that": kind}),
        "perf" => perf_params(&[rest])?,
        "storage" => storage_params(&[rest])?,
        _ => return Err(bad()),
    };
    Ok(Invariant {
        spec: spec.to_string(),
        params,
    })
}

/// Reads the baseline a pixels assertion names, beside `folder` when a saved step names it, and puts it and what it
/// was taken on in the call. A file that is not there is left out, and the daemon says there is no baseline.
pub fn attach_baseline(params: &mut Value, folder: &Path) -> Result<(), Failure> {
    let Some(name) = params["baseline"].as_str().map(str::to_string) else {
        return Ok(());
    };
    if params["update"] == true {
        return Ok(());
    }
    let file = folder.join(&name);
    if let Ok(bytes) = std::fs::read(&file) {
        params["baseline_png"] = json!(base64::engine::general_purpose::STANDARD.encode(bytes));
    }
    if let Some(taken) = taken_on(&sidecar(&file)) {
        params["baseline_meta"] = taken;
    }
    Ok(())
}

/// A baseline named by a saved step stays beside the steps file: a path out of that folder is refused.
pub fn beside(name: &str) -> Result<(), String> {
    let p = Path::new(name);
    if p.is_absolute()
        || p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!(
            "the baseline {name} is outside the steps file's folder. A saved run keeps its pictures beside it or below it."
        ));
    }
    Ok(())
}

/// The file beside a baseline that says what it was taken on.
pub fn sidecar(file: &Path) -> std::path::PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".json");
    name.into()
}

/// What a sidecar says its baseline was taken on, when it is one `--update` wrote.
pub fn taken_on(sidecar: &Path) -> Option<Value> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(sidecar).ok()?).ok()?;
    ["size", "theme", "os"]
        .iter()
        .all(|k| v[k].is_string())
        .then_some(v)
}

/// What a saved assertion does, in words.
pub fn describe(params: &Value) -> String {
    let text = params["text"].as_str().unwrap_or_default();
    match params["that"].as_str().unwrap_or_default() {
        "text" => format!("assert text \"{text}\""),
        "no-text" => format!("assert no-text \"{text}\""),
        "screen" => format!("assert screen \"{text}\""),
        "net-clean" => "assert net clean".into(),
        "perf" => {
            let limits: Limits = serde_json::from_value(params.clone()).unwrap_or_default();
            format!("assert perf {}", limits.words().join(" "))
        }
        "storage" => {
            let mut checks = Vec::new();
            if params["clean"] == true {
                checks.push("clean".to_string());
            }
            if let Some(n) = params["max_added"].as_u64() {
                checks.push(format!("max-added={n}"));
            }
            if params["no_secrets"] == true {
                checks.push("no-secrets".to_string());
            }
            format!("assert storage {}", checks.join(" "))
        }
        "net-seen" => format!("assert net seen \"{text}\""),
        "value" => format!(
            "assert value {} = \"{}\"",
            match (
                params["target"]["text"].as_str(),
                params["target"]["id"].as_str()
            ) {
                (Some(text), _) => format!("\"{text}\""),
                (None, Some(id)) => id.to_string(),
                _ => "the target".into(),
            },
            params["equals"].as_str().unwrap_or_default()
        ),
        "pixels" => format!(
            "assert pixels {}",
            params["baseline"].as_str().unwrap_or_default()
        ),
        other => format!("assert {other}"),
    }
}
