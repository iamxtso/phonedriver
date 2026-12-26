use super::*;

pub(super) async fn look_verb(
    client: &mut Client,
    verb: Verb,
    g: &Globals,
) -> Result<String, Failure> {
    let with = |params: Value| on_device(g, params);
    match verb {
        Verb::Snapshot(SnapshotVerb {
            diff,
            interactive,
            within,
            max_lines,
            full,
        }) => {
            if full && !g.json {
                return Err(Failure::Local("`--full` needs `--json`".into()));
            }
            let mut p = json!({
                "diff": diff,
                "interactive": interactive,
                "max_lines": max_lines,
                "no_settle": g.no_settle,
                "elements": g.json,
                "full": full,
            });
            if let Some(w) = within {
                p["within"] = json!(w.trim_start_matches('@'));
            }
            if let Some(t) = g.timeout {
                p["timeout_ms"] = json!(t);
            }
            let result = client.call("snapshot", with(p)).await?;
            if g.json {
                return Ok(result.to_string());
            }
            let obs: Observation = decode(&result)?;
            let mut out = if obs.text.is_empty() {
                "no change".to_string()
            } else {
                obs.text
            };
            if obs.empty {
                out.push('\n');
                out.push_str(EMPTY_SCREEN);
            }
            Ok(out)
        }
        Verb::Screen(ScreenVerb {
            command: ScreenCommand::Resolve(resolve),
        }) => resolve_file(&resolve.screenshot, &resolve.string).map_err(Failure::Local),
        Verb::Screen(ScreenVerb {
            command: ScreenCommand::Capture(capture),
        }) => {
            let path = crate::output::target(capture.output.as_deref(), "screenshot.png")
                .map_err(Failure::Local)?;
            if let Some(parent) = path.parent()
                && !parent.exists()
            {
                return Err(Failure::Local(format!(
                    "Specified output directory '{}' does not exist",
                    parent.display()
                )));
            }
            let params = json!({
                "annotate": capture.annotate,
                "edge_thresh_weak": capture.edge_thresh_weak,
                "edge_thresh_strong": capture.edge_thresh_strong,
                "min_area": capture.min_area,
                "min_rect": capture.min_rect,
                "min_round": capture.min_round,
                "min_nested_area": capture.min_nested_area,
                "distance": capture.distance,
                "features": capture.features,
                "threshold": capture.threshold,
                "debug": capture.debug,
            });
            if g.json {
                let result = client.call("screen", with(params)).await?;
                let png = result["png"]
                    .as_str()
                    .ok_or_else(|| Failure::Local("the daemon sent no picture".into()))?;
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(png)
                    .map_err(|e| Failure::Local(format!("the daemon sent bad image data: {e}")))?;
                let debug_dir = path.parent().map(|p| p.join("debug"));
                for file in result["debug"].as_array().into_iter().flatten() {
                    let Some(dir) = &debug_dir else {
                        return Err(Failure::Local(
                            "the output path has no parent directory".into(),
                        ));
                    };
                    let (Some(name), Some(encoded)) = (file["name"].as_str(), file["png"].as_str())
                    else {
                        return Err(Failure::Local(
                            "the daemon sent an incomplete debug picture".into(),
                        ));
                    };
                    let data = base64::engine::general_purpose::STANDARD
                        .decode(encoded)
                        .map_err(|e| {
                            Failure::Local(format!("the daemon sent bad debug image data: {e}"))
                        })?;
                    crate::output::write(&dir.join(name), &data).map_err(Failure::Local)?;
                }
                crate::output::write(&path, &bytes).map_err(Failure::Local)?;
                return Ok(result.to_string());
            }
            let shot = client.screen_capture(with(params)).await?;
            for warning in &shot.warnings {
                eprintln!("{warning}");
            }
            let debug_dir = path.parent().map(|p| p.join("debug"));
            let mut said = Vec::new();
            for file in &shot.debug {
                let Some(dir) = &debug_dir else {
                    return Err(Failure::Local(
                        "the output path has no parent directory".into(),
                    ));
                };
                let debug_path = dir.join(&file.name);
                crate::output::write(&debug_path, &file.png).map_err(Failure::Local)?;
                said.push(format!(
                    "{} written to {}",
                    file.description,
                    debug_path.display()
                ));
            }
            crate::output::write(&path, &shot.png).map_err(Failure::Local)?;
            said.push(format!("Screenshot written to {}", path.display()));
            Ok(said.join("\n"))
        }
        Verb::Apps(AppsVerb {
            action: Some(action),
            target,
            permissions,
            file,
        }) => {
            let target = target.ok_or_else(|| {
                Failure::Local(format!("apps {action} needs an app name or a path"))
            })?;
            let p = if action == "install" {
                json!({"action": action, "path": target})
            } else if action == "notify" {
                let payload = match (file, permissions.as_slice()) {
                    (Some(path), []) => std::fs::read_to_string(&path).map_err(|e| {
                        Failure::Local(format!("cannot read {}: {e}", path.display()))
                    })?,
                    (None, [json]) => json.clone(),
                    _ => {
                        return Err(Failure::Local(
                            "apps notify needs the push notification as JSON. Use the `payload` field over MCP, one quoted argument on the command line, or `--file payload.json`.".into(),
                        ));
                    }
                };
                json!({"action": action, "app": target, "payload": payload})
            } else {
                json!({"action": action, "app": target, "permissions": permissions})
            };
            let p = from_here(p, g.folder.as_deref())?;
            let r = client.call("app", with(p)).await?;
            if g.json {
                return Ok(r.to_string());
            }
            Ok(format!("ok {}", r["summary"].as_str().unwrap_or_default()))
        }
        Verb::Apps(..) => {
            let r = client.call("apps", with(json!({}))).await?;
            if g.json {
                return Ok(r.to_string());
            }
            let apps = r.as_array().cloned().unwrap_or_default();
            Ok(apps
                .iter()
                .map(|a| {
                    format!(
                        "{}  {}",
                        a["name"].as_str().unwrap_or_default(),
                        a["id"].as_str().unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
        Verb::Find(FindVerb { text, role }) => {
            let mut p = json!({"text": text});
            if let Some(role) = role {
                p["role"] = role_json(&role)?;
            }
            let r = client.call("find", with(p)).await?;
            if g.json {
                return Ok(r.to_string());
            }
            let lines: Vec<&str> = r
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            Ok(if lines.is_empty() {
                no_match(&text)
            } else {
                lines.join("\n")
            })
        }
        Verb::Perf => {
            let r = client.call("perf", with(json!({}))).await?;
            if g.json {
                return Ok(r.to_string());
            }
            Ok(show_perf(&r))
        }
        _ => unreachable!("execute_verb sends only look verbs here"),
    }
}

/// Substitutes `#N` labels in `text` using the feature metadata inside the annotated PNG at `path`.
pub(crate) fn resolve_file(path: &std::path::Path, text: &str) -> Result<String, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
            return Err(format!(
                "{} does not exist. Run `phonedriver screen capture --annotate` to create one first.",
                absolute.display()
            ));
        }
        Err(e) => {
            let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
            return Err(format!("cannot read {}: {e}", absolute.display()));
        }
    };
    let features = crate::screen::feature_data(&bytes)
        .map_err(|_| format!("No feature data found in {}", path.display()))?;
    Ok(crate::screen::substitute(text, &features))
}

/// `text` with every secret the daemon remembers masked: for text this process made from what the screen shows, such
/// as the words a comparison read from a screenshot (decision D105).
pub(crate) async fn masked(client: &mut Client, text: &str) -> Result<String, Failure> {
    let reply = client.call("mask", json!({"text": text})).await?;
    Ok(reply["text"].as_str().unwrap_or_default().to_string())
}

pub(super) fn no_match(text: &str) -> String {
    let refs = text
        .split('|')
        .all(|q| crate::daemon::session::ref_query(q).is_some());
    if refs {
        "no match on this screen\nhint: These refs are not on the current screen. Run `phonedriver snapshot` to get current refs.".to_string()
    } else if text.contains(['[', '(', '\\']) {
        "no match on this screen\nhint: `find` matches element text, not pattern expressions. Use `phonedriver find \"word\"` or `phonedriver find \"A|B\"`.".to_string()
    } else {
        "no match on this screen\nhint: Run `phonedriver screen capture` to look at the screen. `find` only searches the element list. Text drawn in a picture or custom view may not appear in the element list.".to_string()
    }
}
