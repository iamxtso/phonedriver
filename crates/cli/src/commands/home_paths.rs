use super::*;
use phonedriver_core::home;
use phonedriver_core::store;

struct Entry {
    key: &'static str,
    path: PathBuf,
    consequence: &'static str,
}

fn entries(roots: &home::Roots) -> Vec<Entry> {
    vec![
        Entry {
            key: "config",
            path: home::config_file(roots),
            consequence: "you lose farm host settings in config.toml; a new empty config.toml is created on the next command",
        },
        Entry {
            key: "daemon_log",
            path: home::daemon_log(roots),
            consequence: "past daemon log lines are lost; the next daemon creates a new log",
        },
        Entry {
            key: "store",
            path: home::store_db(roots),
            consequence: "all traces, actions, blob references, recordings metadata, checkpoints, settings/demo/env records, tokens, forks, default device and wifi state are lost",
        },
        Entry {
            key: "blobs",
            path: home::blobs_dir(roots),
            consequence: "saved action pictures are lost; unreferenced blobs are pruned by reachability",
        },
        Entry {
            key: "recordings",
            path: home::recordings_dir(roots),
            consequence: "recorded videos and their .steps files are lost; files older than 24 h are pruned",
        },
        Entry {
            key: "cache",
            path: home::cache(roots),
            consequence: "safe to delete; regenerable cache (tmp screenshots/staging, platform-tools, ddi, simio, cmio, runner builds)",
        },
        Entry {
            key: "cache_tmp",
            path: home::tmp_dir(roots),
            consequence: "temporary screenshots and staging are lost; rebuilt on demand and pruned after 24 h",
        },
        Entry {
            key: "platform_tools",
            path: home::platform_tools_dir(roots),
            consequence: "the downloaded Android platform-tools are lost; doctor can download them again",
        },
        Entry {
            key: "ddi",
            path: home::ddi_dir(roots),
            consequence: "downloaded iOS Developer Disk Image files are lost; ios setup --download-ddi can fetch them again",
        },
        Entry {
            key: "simio",
            path: home::simio_dir(roots),
            consequence: "the compiled SimIO helper is lost; it is rebuilt on the next iOS Simulator use",
        },
        Entry {
            key: "cmio",
            path: home::cmio_dir(roots),
            consequence: "the compiled CMIO helper is lost; it is rebuilt on the next iOS Simulator use",
        },
        Entry {
            key: "runner",
            path: home::runner_cache_dir(roots),
            consequence: "iOS runner builds, derived data and logs are lost; the next use rebuilds them",
        },
        Entry {
            key: "camera",
            path: home::camera_dir(roots),
            consequence: "camera injection images are lost; the next camera command rewrites them",
        },
        Entry {
            key: "sims",
            path: home::sims_dir(roots),
            consequence: "iOS Simulator forks made by fork are lost; fork list forgets the missing copies",
        },
        Entry {
            key: "runtime",
            path: roots.runtime.clone(),
            consequence: "socket, lock and live keys are removed; a running daemon's clients lose their connection and the next daemon recreates them; no durable data is lost",
        },
        Entry {
            key: "socket",
            path: crate::daemon::socket::socket_path(),
            consequence: "clients lose their connection; the daemon recreates the socket on the next start",
        },
    ]
}

fn store_json(roots: &home::Roots) -> serde_json::Value {
    let path = home::store_db(roots);
    let exists = path.exists();
    let schema = store::existing_schema(roots);
    let error = match &schema {
        Err(e) => Some(e.clone()),
        Ok(Some(v)) if *v > store::SCHEMA_VERSION => Some(format!(
            "{} uses schema version {} (this version supports {}); upgrade phonedriver or set another PHONEDRIVER_HOME",
            path.display(),
            v,
            store::SCHEMA_VERSION
        )),
        Ok(Some(v)) if *v != 0 && *v != store::SCHEMA_VERSION => Some(format!(
            "{} uses unsupported schema version {} (this version supports {})",
            path.display(),
            v,
            store::SCHEMA_VERSION
        )),
        _ => None,
    };
    json!({
        "path": path.display().to_string(),
        "exists": exists,
        "schema": schema.ok().flatten(),
        "supported": error.is_none(),
        "error": error,
    })
}

pub fn run(json_mode: bool) -> ExitCode {
    let roots = crate::daemon::socket::roots();
    let foreign = home::foreign_entries(&roots);
    let store = store_json(&roots);
    let entries = entries(&roots);
    let expected_sock = home::socket_path(&roots);
    let actual_sock = crate::daemon::socket::socket_path();
    let socket_note = (actual_sock != expected_sock).then(|| {
        format!(
            "socket path is longer than the Unix sun_path limit; using {}",
            actual_sock.display()
        )
    });
    let mut paths = serde_json::Map::new();
    let mut path_info = Vec::new();
    for entry in &entries {
        let exists = entry.path.exists();
        paths.insert(entry.key.into(), json!(entry.path.display().to_string()));
        path_info.push(json!({
            "name": entry.key,
            "path": entry.path.display().to_string(),
            "exists": exists,
            "consequence": entry.consequence,
        }));
    }
    if json_mode {
        let mut notes = roots.notes.clone();
        if let Some(note) = &socket_note {
            notes.push(note.clone());
        }
        println!(
            "{}",
            json!({
                "root": roots.root.display().to_string(),
                "root_exists": roots.root.is_dir(),
                "root_consequence": "deleting the root removes config.toml, daemon.log, store.db, blobs, recordings and cache; all local phonedriver data is lost",
                "source": roots.source,
                "runtime": roots.runtime.display().to_string(),
                "layout": home::LAYOUT,
                "schema": store::SCHEMA_VERSION,
                "paths": paths,
                "entries": path_info,
                "foreign": foreign,
                "notes": notes,
                "store": store,
                "socket": actual_sock.display().to_string(),
            })
        );
        return ExitCode::SUCCESS;
    }
    println!(
        "{:<15} {}  ({}, {})",
        "root",
        roots.root.display(),
        roots.source,
        if roots.root.is_dir() {
            "exists"
        } else {
            "missing"
        }
    );
    println!(
        "{:<15} {} schema {}",
        "layout",
        home::LAYOUT,
        store::SCHEMA_VERSION
    );
    if !foreign.is_empty() {
        println!("{:<15} {}", "foreign", foreign.join(", "));
        println!("{:<15} {}", "", home::foreign_error(&roots, &foreign));
    }
    for entry in &entries {
        let exists = entry.path.exists();
        let shown = entry
            .path
            .strip_prefix(&roots.root)
            .map(|rel| rel.display().to_string())
            .unwrap_or_else(|_| entry.path.display().to_string());
        println!(
            "{:<15} {}  {} — {}",
            entry.key,
            shown,
            if exists { "exists" } else { "missing" },
            entry.consequence
        );
        if entry.key == "store" {
            match store.get("error").and_then(|v| v.as_str()) {
                Some(e) => println!("{:<15} {e}", ""),
                None if store["exists"] == false => println!(
                    "{:<15} not created yet; the next command that needs the store creates schema {} ({})",
                    "",
                    store::SCHEMA_VERSION,
                    home::LAYOUT
                ),
                None => {}
            }
        }
    }
    if let Some(note) = socket_note {
        println!("{:<15} {note}", "note");
    }
    for note in &roots.notes {
        println!("{:<15} {note}", "note");
    }
    ExitCode::SUCCESS
}
