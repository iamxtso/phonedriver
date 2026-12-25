use super::*;

pub(super) async fn look_verb(
    client: &mut Client,
    verb: Verb,
    g: &Globals,
) -> Result<String, Failure> {
    let with = |params: Value| on_device(g, params);
    match verb {
        Verb::Layout(LayoutVerb {
            flat,
            full,
            no_idle,
            pretty,
            output,
        }) => {
            let result = client
                .call(
                    "layout",
                    with(json!({"flat": flat, "full": full, "no_idle": no_idle})),
                )
                .await?;
            let raw = result["json"].as_str().unwrap_or("[]").to_string();
            let text = if pretty {
                serde_json::from_str::<Value>(&raw)
                    .ok()
                    .and_then(|v| serde_json::to_string_pretty(&v).ok())
                    .unwrap_or(raw)
            } else {
                raw
            };
            if let Some(out) = output {
                let path =
                    crate::output::target(Some(&out), "layout.json").map_err(Failure::Local)?;
                crate::output::write(&path, text.as_bytes()).map_err(Failure::Local)?;
                return Ok(format!("Layout written to {}", path.display()));
            }
            if g.json {
                return Ok(result.to_string());
            }
            Ok(text)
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
        Verb::Logs(LogsVerb {
            app,
            grep,
            head,
            since,
            net,
            failed,
            paths,
        }) => {
            let r = client
                .call(
                    "logs",
                    with(
                        json!({"app": app, "grep": grep, "head": head, "since_s": since, "net": net, "failed": failed, "paths": paths}),
                    ),
                )
                .await?;
            if g.json {
                return Ok(r.to_string());
            }
            if net {
                return Ok(show_requests(&r, failed));
            }
            Ok(show_logs(&r, since.unwrap_or(60)))
        }
        Verb::Notifications(NotificationsVerb { app, limit }) => {
            let r = client
                .call("notifications", with(json!({"app": app, "limit": limit})))
                .await?;
            if g.json {
                return Ok(r.to_string());
            }
            Ok(show_notifications(&r))
        }
        Verb::Page(PageVerb { grep, all }) => {
            let r = client
                .call("page", with(json!({"grep": grep, "all": all})))
                .await?;
            if g.json {
                return Ok(r.to_string());
            }
            Ok(show_page(&r, grep.as_deref()))
        }
        Verb::Apps(AppsVerb {
            action: Some(action),
            target,
            permissions,
            file,
        }) => {
            let target = target
                .ok_or_else(|| Failure::Local(format!("apps {action} needs an app or a path")))?;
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
                            "apps notify needs the push notification as JSON: the `payload` field over MCP, one quoted argument or `--file payload.json` on the command line".into(),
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
        Verb::Where(WhereVerb { target }) => {
            let p =
                json!({"target": parse_target(&target), "folder": std::env::current_dir().ok()});
            let r = client.call("where", with(p)).await?;
            Ok(if g.json {
                r.to_string()
            } else {
                r["line"].as_str().unwrap_or_default().to_string()
            })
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
        Verb::Files(FilesVerb {
            action, name, to, ..
        }) => {
            let mut p = json!({});
            match (action.as_str(), &name) {
                ("list", None) => {}
                (_, Some(name)) => p[action.as_str()] = json!(name),
                (_, None) => {
                    return Err(Failure::Local(format!(
                        "files {action} needs the file: `files {action} <name>`"
                    )));
                }
            }
            if let Some(to) = to {
                p["to"] = json!(to);
            }
            if let Some(folder) = &g.files {
                p["folder"] = json!(folder);
            }
            let r = client.call("files", with(p)).await?;
            if g.json {
                return Ok(r.to_string());
            }
            if let Some(files) = r["files"].as_array() {
                return Ok(listed(files, &r, name.as_deref()));
            }
            let text = |name: &str| r[name].as_str().unwrap_or_default();
            let (from, to) = match r["pushed"].as_str() {
                Some(name)
                    if r["to"] == "photos" && text("device_path").starts_with("/sdcard/") =>
                {
                    (
                        name.to_string(),
                        format!("{}, where the gallery shows it", text("device_path")),
                    )
                }
                Some(name) => (name.to_string(), text("device_path").to_string()),
                None => (
                    text("pulled").to_string(),
                    format!("{} in the allowed folder", text("file")),
                ),
            };
            Ok(format!(
                "ok copied {from} to {to} · {} bytes · sha256 {}",
                r["bytes"],
                text("sha256")
            ))
        }
        Verb::Routes(RoutesVerb { app, fuzz }) => {
            let r = client
                .call("routes", with(json!({"app": app, "fuzz": fuzz})))
                .await?;
            if g.json {
                return Ok(r.to_string());
            }
            Ok(show_routes(&r))
        }
        Verb::Drain(DrainVerb { app, begin, idle }) => {
            let r = client
                .call(
                    "drain",
                    with(json!({"app": app, "begin": begin, "idle_s": idle})),
                )
                .await?;
            if g.json {
                return Ok(r.to_string());
            }
            Ok(show_drain(&r))
        }
        Verb::Storage(StorageVerb { app, begin }) => {
            let r = client
                .call("storage", with(json!({"app": app, "begin": begin})))
                .await?;
            if g.json {
                return Ok(r.to_string());
            }
            Ok(show_storage(&r))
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
            return Err(format!("'{}' does not exist", path.display()));
        }
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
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

/// Says on a terminal how long a person has had, in one line that is rewritten each second, until `work` is done.
pub(super) fn wait_asked(condition: &str, app: Option<&str>) -> Result<Value, Failure> {
    Ok(wait_condition(condition, app))
}

pub(super) fn wait_condition(condition: &str, app: Option<&str>) -> Value {
    if let Some(state) = condition.strip_prefix("vpn:") {
        return json!({"vpn": state});
    }
    if let Some(pattern) = condition.strip_prefix("log:") {
        return json!({"log": {"pattern": pattern, "app": app}});
    }
    if let Some(pattern) = condition.strip_prefix("notification:") {
        return json!({"notification": {"pattern": pattern, "app": app}});
    }
    if let Some(text) = condition.strip_prefix("request:") {
        return json!({"request": text.trim_matches('"')});
    }
    match condition.strip_prefix("gone:") {
        Some(rest) => json!({"gone": parse_target(rest)}),
        None if condition == "settled" => json!({"settled": true}),
        None => json!({"appears": parse_target(condition)}),
    }
}

pub(super) fn no_match(text: &str) -> String {
    let refs = text
        .split('|')
        .all(|q| crate::daemon::session::ref_query(q).is_some());
    if refs {
        "no match on this screen\nhint: those refs are not on the current screen; run `phonedriver layout` to see current refs".to_string()
    } else if text.contains(['[', '(', '\\']) {
        "no match on this screen\nhint: `find` matches words and A|B, not patterns".to_string()
    } else {
        format!(
            "no match on this screen\nhint: `phonedriver scroll down --until {text:?}` looks further down the list"
        )
    }
}
