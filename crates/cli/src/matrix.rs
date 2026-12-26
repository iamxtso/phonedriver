//! `replay --persona` (decisions D536 and D537): one saved run for each persona, with its values in the blanks.

use std::path::{Path, PathBuf};

use base64::Engine;
use serde_json::{Value, json};

use crate::client::{Client, Failure};
use crate::commands::{Globals, Replay, pin_for_a_run, put_back_after_a_run};
use phonedriver_core::render::plural;

pub struct Args {
    pub file: PathBuf,
    pub vars: Vec<(String, String)>,
    /// The test personas (D536) the run is repeated with: each fills the blanks of the steps with its values.
    pub personas: Vec<String>,
}

#[derive(Clone)]
struct Cell {
    id: String,
    pairs: Vec<(String, String)>,
}

struct Outcome {
    cell: Cell,
    failed: Option<String>,
    shot: Option<String>,
}

fn slug(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

fn vars_of(args: &Args, persona: &str) -> Vec<(String, String)> {
    let mut vars = phonedriver_core::personas::get(persona)
        .map(|p| p.vars())
        .unwrap_or_default();
    vars.extend(args.vars.clone());
    vars
}

async fn run_cell(
    client: &mut Client,
    device: &Option<String>,
    args: &Args,
    cell: Cell,
    out: &Path,
) -> Outcome {
    let with = |mut p: Value| {
        if let Some(d) = device {
            p["device"] = json!(d);
        }
        p
    };
    let act = |action: Value| with(json!({"action": action, "settle": true}));
    let fail = |cell: Cell, why: String| Outcome {
        cell,
        failed: Some(why),
        shot: None,
    };
    let pinned = !cell.pairs.is_empty();
    if pinned
        && let Err(f) = pin_for_a_run(client, &with, Path::new("this cell"), &cell.pairs).await
    {
        return fail(cell, f.message());
    }
    let put_back = async |client: &mut Client| {
        if pinned {
            put_back_after_a_run(client, &with)
                .await
                .err()
                .into_iter()
                .collect::<Vec<String>>()
        } else {
            Vec::new()
        }
    };
    let read = Replay::read(&args.file, 1, vars_of(args, &cell.id)).map_err(|f| f.message());
    let run = match read {
        Ok(run) => run,
        Err(why) => {
            let back = put_back(client).await;
            let why = std::iter::once(why)
                .chain(back)
                .collect::<Vec<_>>()
                .join(". ");
            return fail(cell.clone(), why);
        }
    };
    let played = run.play(client, &act, &with, true).await;
    let mut shot = None;
    let failed = match played {
        Ok(_) => None,
        Err(f) => {
            if let Ok(r) = client
                .call("screenshot", with(json!({"inline": true})))
                .await
                && let Some(bytes) = r["data_b64"]
                    .as_str()
                    .and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok())
            {
                let path = out.join(format!("{}.png", slug(&cell.id)));
                if std::fs::write(&path, bytes).is_ok() {
                    shot = Some(path.display().to_string());
                }
            }
            Some(f.message().lines().next().unwrap_or_default().to_string())
        }
    };
    let back = put_back(client).await;
    let failed = match (failed, back.is_empty()) {
        (f, true) => f,
        (f, false) => Some(f.into_iter().chain(back).collect::<Vec<_>>().join(". ")),
    };
    Outcome { cell, failed, shot }
}

/// What a persona run is refused for, before any step runs (decision D537): a name that is no persona, a blank a
/// persona does not define, and a blank of a step that types a secret, which a persona never fills.
fn check_personas(args: &Args) -> Result<(), Failure> {
    use phonedriver_core::personas::{self, BLANKS};
    let text = std::fs::read_to_string(&args.file)
        .map_err(|e| Failure::Local(format!("cannot read {}: {e}", args.file.display())))?;
    let steps: Vec<Value> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let given: std::collections::BTreeSet<&str> =
        args.vars.iter().map(|(k, _)| k.as_str()).collect();
    for (i, step) in steps
        .iter()
        .enumerate()
        .flat_map(|(i, step)| crate::scene::each(step).into_iter().map(move |s| (i, s)))
    {
        if !holds_secret(&step["params"]) {
            continue;
        }
        let blanks = crate::variables::names_in(&step["params"]);
        if let Some(blank) = blanks
            .iter()
            .find(|b| !given.contains(b.as_str()) && BLANKS.contains(&b.as_str()))
        {
            return Err(Failure::Local(format!(
                "step {} types a secret and holds {{{{{blank}}}}}. A persona never fills a blank of a secret step. Give it with `--var {blank}=VALUE`.",
                i + 1
            )));
        }
    }
    for name in &args.personas {
        let Some(p) = personas::get(name) else {
            return Err(Failure::Local(format!(
                "`{name}` is not a persona. The personas are {}.",
                personas::names()
            )));
        };
        let mut values: std::collections::BTreeMap<String, String> = p.vars().into_iter().collect();
        values.extend(args.vars.iter().cloned());
        if let Err(missing) = crate::variables::fill(&steps, 1, &values) {
            let names: Vec<String> = missing
                .iter()
                .map(|b| format!("{{{{{}}}}}", b.name))
                .collect();
            return Err(Failure::Local(format!(
                "persona `{name}` does not give {}. Add `--var NAME=VALUE`. A persona gives {}.",
                names.join(", "),
                BLANKS
                    .iter()
                    .map(|b| format!("{{{{{b}}}}}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
    }
    Ok(())
}

fn holds_secret(v: &Value) -> bool {
    match v {
        Value::Object(o) => {
            o.get("secret").and_then(Value::as_bool) == Some(true)
                || o.contains_key("secret_env")
                || o.values().any(holds_secret)
        }
        Value::Array(a) => a.iter().any(holds_secret),
        _ => false,
    }
}

fn report(
    args: &Args,
    all: &[Cell],
    results: &[(Option<String>, Outcome)],
    json_out: bool,
) -> String {
    let failed: Vec<&(Option<String>, Outcome)> =
        results.iter().filter(|(_, o)| o.failed.is_some()).collect();
    let shape = plural(args.personas.len() as u64, "persona");
    let head = format!(
        "replay {} · {shape} = {} · {} passed, {} failed",
        args.file.display(),
        plural(all.len() as u64, "run"),
        all.len() - failed.len(),
        failed.len()
    );
    if json_out {
        return json!({
            "devices_failed": [],
            "runs": all.len(),
            "failed": failed.iter().map(|(d, o)| json!({"run": o.cell.id, "device": d, "why": o.failed, "screenshot": o.shot})).collect::<Vec<_>>(),
            "findings": [],
        })
        .to_string();
    }
    let mut lines = vec![head];
    for (_, o) in results.iter().filter(|(_, o)| o.failed.is_none()) {
        lines.push(format!("ok {}", o.cell.id));
    }
    for (d, o) in &failed {
        let dev = d.as_deref().map(|d| format!(" on {d}")).unwrap_or_default();
        let shot = o
            .shot
            .as_deref()
            .map(|s| format!(" · {s}"))
            .unwrap_or_default();
        let why = o.failed.as_deref().unwrap_or_default();
        let next = match why.ends_with(crate::commands::ANOTHER_BUILD) {
            true => ". Install that build again, or save the steps on this one.",
            false => "",
        };
        lines.push(format!("failed {}{dev}: {why}{next}{shot}", o.cell.id));
    }
    lines.join("\n")
}

pub async fn run(client: &mut Client, g: &Globals, args: Args) -> Result<String, Failure> {
    let steps = &args.file;
    let base = crate::envfile::chosen(steps, None, false)
        .map_err(Failure::Local)?
        .map(|(_, pairs)| pairs)
        .unwrap_or_default();
    check_personas(&args)?;
    let all: Vec<Cell> = args
        .personas
        .iter()
        .map(|name| Cell {
            id: name.clone(),
            pairs: base
                .iter()
                .filter(|(k, _)| k != "persona")
                .cloned()
                .collect(),
        })
        .collect();
    for cell in &all {
        Replay::read(steps, 1, vars_of(&args, &cell.id))?;
    }
    let out = PathBuf::from(format!(
        "personas-{}",
        steps.file_stem().and_then(|s| s.to_str()).unwrap_or("run")
    ));
    std::fs::create_dir_all(&out)
        .map_err(|e| Failure::Local(format!("cannot create {}: {e}", out.display())))?;
    let device = g.device.clone();
    let mut results: Vec<(Option<String>, Outcome)> = Vec::new();
    for cell in all.iter().cloned() {
        let outcome = run_cell(client, &device, &args, cell, &out).await;
        results.push((device.clone(), outcome));
    }
    let _ = std::fs::remove_dir(&out);
    let said = report(&args, &all, &results, g.json);
    if results.iter().any(|(_, o)| o.failed.is_some()) {
        return Err(Failure::Report(said));
    }
    Ok(said)
}
