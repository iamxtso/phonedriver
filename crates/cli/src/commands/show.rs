use super::*;

pub(super) async fn screen_now(
    client: &mut Client,
    with: &(dyn Fn(Value) -> Value + Sync),
) -> Option<String> {
    let reply = client.call("snapshot", with(json!({}))).await.ok()?;
    reply["text"].as_str().map(str::to_string)
}

/// `record`: where a started recording goes, or the finished file with its length, size and steps file.
pub(crate) fn show_record(result: &Value) -> String {
    let path = result["path"].as_str().unwrap_or_default();
    let Some(ms) = result["ms"].as_u64() else {
        let mut out = format!("recording the screen to {path}. `phonedriver record stop` ends it");
        if let Some(fps) = result["fps"].as_u64() {
            out.push_str(&format!(" and makes the {fps} fps copy"));
            if result["ripples"] == true {
                out.push_str(" with tap ripples");
            }
        }
        return out;
    };
    let bytes = result["bytes"].as_u64().unwrap_or(0);
    let size = if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1e6)
    } else {
        format!("{} kB", bytes.div_ceil(1000))
    };
    let mut frames = format!("{} frames", result["frames"]);
    if let Some(fps) = result["fps"].as_u64() {
        frames.push_str(&format!(
            " at {fps} fps ({} from the device)",
            result["pictures"]
        ));
    }
    let mut out = format!(
        "{path}\n{:.1} s, {}x{}, {frames}, {size}",
        ms as f64 / 1000.0,
        result["width"],
        result["height"],
    );
    if let Some(steps) = result["steps_path"].as_str() {
        out.push_str(&format!(
            "\nsteps: {} with their times in {steps}",
            result["steps"]
        ));
    }
    if let Some(drawn) = result["ripples"].as_u64() {
        let taps = if drawn == 1 { "tap" } else { "taps" };
        out.push_str(&format!("\nripples: {drawn} {taps} drawn"));
    }
    if let Some(why) = result["uncomposed"].as_str() {
        out.push_str(&format!(
            "\nno copy was made ({why}): the file is the device's own recording"
        ));
    }
    if let Some(why) = result["early"].as_str() {
        out.push_str(&format!("\nended early: {why}"));
    }
    out
}

/// `logs` with `net`: how many earlier requests were left out, then a line each, newest last.
pub(crate) fn show_requests(result: &Value, failed: bool) -> String {
    let lines: Vec<&str> = result["requests"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if lines.is_empty() {
        let what = if failed {
            "no request failed"
        } else {
            "no requests were seen"
        };
        return format!(
            "{what} in this session. Requests are seen from a page in Chrome or a debug build's web view on Android, and from an app started with `launch <app> --expect net` on an iOS Simulator or an iPhone on the cable."
        );
    }
    let mut out = Vec::new();
    if let Some(n) = result["omitted"].as_u64().filter(|n| *n > 0) {
        out.push(format!("… {n} earlier requests (set head to 0 for all)"));
    }
    out.extend(lines.iter().map(|l| l.to_string()));
    if result["paths_left_out"] == true {
        out.push(crate::wire::PATHS_NOTE.to_string());
    }
    out.join("\n")
}

/// `setting`: the matching lines of a search, `key = value` for a read, `ok key = value` and the screen change for
/// a write, or the action line of an opened screen.
pub(crate) fn show_setting(result: &Value, asked: &str, json: bool) -> Result<String, Failure> {
    if json {
        return Ok(result.to_string());
    }
    if let Some(lines) = result["lines"].as_array() {
        let mut out: Vec<String> = lines
            .iter()
            .filter_map(|l| l.as_str().map(String::from))
            .collect();
        if out.is_empty() {
            return Ok(format!(
                "no setting matches {asked:?}. Try another word, or use `phonedriver setting get <key>` if you know the key."
            ));
        }
        match result["more"].as_u64() {
            Some(n) if n > 0 => out.push(format!("… {n} more. Add a word to narrow.")),
            _ => {}
        }
        return Ok(out.join("\n"));
    }
    let was = |key: &str| match result["was"].as_str().or(result["was"][key].as_str()) {
        Some(before) => format!(" (was {before})"),
        None => String::new(),
    };
    let mut out = if let Some(lines) = result["restored"].as_array() {
        if lines.is_empty() {
            return Ok("nothing to restore. No setting that phonedriver changed on this device is still changed.".into());
        }
        lines
            .iter()
            .map(|l| {
                let text = |name: &str| l[name].as_str().unwrap_or_default();
                let (key, value, before) = (text("key"), text("value"), text("was"));
                match text("state") {
                    "restored" => format!("ok {key} = {value} (was {})", text("from")),
                    "already" => format!("{key} = {value} already"),
                    "kept" => format!(
                        "kept {key} = {value}: someone changed it since phonedriver did (before that: {before})"
                    ),
                    _ => format!("NOT restored {key} = {value} (before: {before}): {}", text("why")),
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    } else if let Some(values) = result["values"].as_object() {
        values
            .iter()
            .map(|(k, v)| format!("ok {k} = {}{}", v.as_str().unwrap_or_default(), was(k)))
            .collect::<Vec<_>>()
            .join("\n")
    } else if let Some(key) = result["key"].as_str() {
        let value = result["value"].as_str().unwrap_or_default();
        if result.get("action").is_none() {
            return Ok(match result["hint"].as_str() {
                Some(hint) => format!("{key} = {value}\nnote: {hint}"),
                None => format!("{key} = {value}"),
            });
        }
        format!("ok {key} = {value}{}", was(key))
    } else {
        return show_action(result, false);
    };
    let Some(action) = result.get("action") else {
        return Ok(out);
    };
    if action["changed"] == true {
        let seen = show_action(action, false)?;
        let seen = seen
            .strip_prefix("ok set")
            .or(seen.strip_prefix("ok restored"))
            .unwrap_or(&seen);
        out.push_str("\nscreen: ");
        out.push_str(seen.trim_start_matches(" · "));
    }
    Ok(out)
}

pub(super) fn order_texts(list: &Value) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| o.as_str().map(str::to_string))
        .collect()
}

/// Writes the orders in force when a run is saved (the session's, then the save's own `--expect`) onto each action
/// step, so a replay meets the same interruptions the same way (decision D152).
pub(super) fn keep_orders(
    steps: &mut [Value],
    session: &Value,
    own: &[String],
) -> Result<(), String> {
    use phonedriver_core::orders::{Order, merged};
    let held = Order::parse_all(&order_texts(session))?;
    let all = merged(&held, &Order::parse_all(own)?);
    if all.is_empty() {
        return Ok(());
    }
    for step in steps.iter_mut().filter(|s| s["method"] == "act") {
        let own = Order::parse_all(&order_texts(&step["expect"]))?;
        let all: Vec<String> = merged(&own, &all).iter().map(ToString::to_string).collect();
        step["expect"] = json!(all);
    }
    Ok(())
}

/// A replayed step's saved orders go before the call's own, as a session's go before a call's.
pub(super) fn add_saved_orders(params: &mut Value, saved: &Value) -> Result<(), String> {
    use phonedriver_core::orders::{Order, merged};
    if saved.as_array().is_none_or(Vec::is_empty) {
        return Ok(());
    }
    let kept = Order::parse_all(&order_texts(saved))
        .map_err(|why| format!("a step's saved orders are not valid: {why}"))?;
    let call = Order::parse_all(&order_texts(&params["expect"]))?;
    let all: Vec<String> = merged(&kept, &call)
        .iter()
        .map(ToString::to_string)
        .collect();
    params["expect"] = json!(all);
    Ok(())
}

/// ` · animating: @e12` for what kept moving by itself while the action settled, or nothing (D154). A region no
/// element holds is `the 281x216 region at 17,706`: size, then where its corner is.
pub(super) fn animating_words(animating: &[crate::wire::Animating]) -> String {
    if animating.is_empty() {
        return String::new();
    }
    let named: Vec<String> = animating
        .iter()
        .map(|a| match a.r#ref {
            Some(r) => format!("@{r}"),
            None => format!(
                "the {}x{} region at {},{}",
                a.region.w.round(),
                a.region.h.round(),
                a.region.x.round(),
                a.region.y.round()
            ),
        })
        .collect();
    format!(" · animating: {}", named.join(", "))
}

/// A reply's requests, each as `net <method> <path> <status> in <time>` (decision D214).
pub(super) fn net_lines(result: &Value) -> Vec<String> {
    result["net"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|line| format!("net {line}"))
        .collect()
}

/// A reply's `perf` line: what the action cost the app, printed only when it was notable (decision D445).
pub(super) fn perf_lines(result: &Value) -> Vec<String> {
    let perf = &result["perf"];
    let Some(line) = perf["line"].as_str().filter(|l| !l.is_empty()) else {
        return Vec::new();
    };
    if perf["notable"] == true {
        vec![format!("perf {line}")]
    } else {
        Vec::new()
    }
}

/// `phonedriver perf`: what the session's measured actions cost, the notable ones named (decision D446).
pub(crate) fn show_perf(result: &Value) -> String {
    let measured = result["measured"].as_u64().unwrap_or(0);
    let unread = result["unmeasured"].as_u64().unwrap_or(0);
    let notable = result["notable"].as_array().cloned().unwrap_or_default();
    if measured == 0 {
        let unread = match unread {
            0 => String::new(),
            n => format!(" ({n} could not be read)"),
        };
        return format!("perf no action measured yet{unread}: run an action with `--expect perf`");
    }
    let mut head = format!(
        "perf {} measured, {} notable",
        plural(measured, "action"),
        notable.len()
    );
    if unread > 0 {
        head.push_str(&format!(", {unread} could not be read"));
    }
    let mut out = vec![head];
    for n in &notable {
        out.push(format!(
            "  step {} {}: {}",
            n["step"],
            n["did"].as_str().unwrap_or_default(),
            n["line"].as_str().unwrap_or_default()
        ));
    }
    let mut tail = Vec::new();
    if let (Some(a), Some(b)) = (
        result["mem_first_mb"].as_u64(),
        result["mem_last_mb"].as_u64(),
    ) {
        tail.push(format!("memory {a} to {b} MB over the session"));
    }
    if let Some(w) = result["worst_ms"].as_u64() {
        tail.push(format!(
            "worst frame {w} ms (step {})",
            result["worst_step"]
        ));
    }
    if !tail.is_empty() {
        out.push(tail.join(", "));
    }
    if let Some(why) = result["frames_unread"].as_str() {
        out.push(format!("frame times: {why}"));
    }
    out.join("\n")
}

/// The hint under a tap whose frames moved and whose element lines did not: the two readings the tree cannot tell
/// apart, and the call that does (decision D1189).
pub(crate) const NO_CHANGE: &str = " · no change after ";
pub(crate) const REDRAWN: &str = "hint: The screen drew a change, but no listed element changed. The app may have ignored the tap, or it may show the new state without changing an element line. Run `phonedriver snapshot` to check the screen before you tap again.";

pub(crate) fn taps(summary: &str) -> bool {
    summary.starts_with("tapped") || summary.starts_with("long-pressed")
}

pub(crate) fn show_action(result: &Value, json: bool) -> Result<String, Failure> {
    if json {
        return Ok(result.to_string());
    }
    let r: ActionResult = decode(result)?;
    let unconfirmed =
        r.verified == Some(false) && r.summary.starts_with(crate::wire::NOT_CONFIRMED);
    let mut head = if unconfirmed {
        r.summary.clone()
    } else {
        format!("ok {}", r.summary)
    };
    match (&r.verified, &r.unverified) {
        _ if unconfirmed => {}
        (Some(true), _) => head.push_str(" · verified"),
        (Some(false), Some(u)) => head.push_str(&format!(" · NOT verified: {}", u.shows)),
        (Some(false), None) => head.push_str(" · NOT verified"),
        _ => {}
    }
    let mut redrawn = false;
    if r.settle_ms > 0 || r.settled {
        if !r.settled {
            // Benchmark passes p6 and p7 (2026-11-10, a slow emulator): 17 launches answered "not settled after", and
            // agents followed most of them with a snapshot or a screenshot to check lines that were already current.
            head.push_str(&format!(
                " · still animating after {}ms, read as it is now",
                r.settle_ms
            ));
            if let Some(b) = r.observation.still_changing {
                head.push_str(&format!(
                    " (still changing at {},{} {}x{})",
                    b.x.round(),
                    b.y.round(),
                    b.w.round(),
                    b.h.round()
                ));
            }
            if let Some(phonedriver_core::nochange::NoChange::Behind { ms }) = r.nochange {
                head.push_str(&format!(". {}", phonedriver_core::nochange::behind(ms)));
            }
        } else if let Some(why) = &r.nochange {
            head.push_str(&format!(" · {}", why.words(&r.summary)));
        } else if !r.changed {
            head.push_str(&format!("{NO_CHANGE}{}ms", r.settle_ms));
        } else if r.observation.kind == Kind::Full {
            head.push_str(" · new screen");
        } else if r.observation.text.is_empty() && r.verified.is_none() {
            redrawn = !r.observation.empty;
            head.push_str(if r.observation.empty {
                " · the screen changed"
            } else {
                " · no element changed"
            });
        }
    }
    if r.observation.loading && r.observation.kind != Kind::Full {
        head.push_str(" · still loading");
    }
    head.push_str(&animating_words(&r.animating));
    if r.moving {
        head.push_str(" · the screen was already changing when the tap began");
    }
    if r.woke {
        head.push_str(" · woke the screen first");
    }
    if r.unlocked {
        head.push_str(" · swiped the lock screen away first");
    }
    let mut out = head;
    let net = net_lines(result);
    for line in net.iter().chain(&perf_lines(result)) {
        out.push('\n');
        out.push_str(line);
    }
    for row in &r.rows {
        out.push_str("\n  ");
        out.push_str(row);
    }
    if !r.observation.text.is_empty() {
        out.push('\n');
        if !r.rows.is_empty() {
            out.push_str(if r.observation.kind == Kind::Full {
                "screen now:\n"
            } else {
                "screen now, against what you last saw:\n"
            });
        }
        out.push_str(&r.observation.text);
    }
    if let Some(crash) = &r.crashed {
        out.push('\n');
        let device = r.observation.header.device.as_ref();
        let simulator = device.is_some_and(|d| d.id.starts_with("sim:"));
        out.push_str(&fault_lines(crash, simulator));
    }
    if r.observation.empty {
        if let Some(u) = &r.unverified {
            out.push_str("\nhint: ");
            out.push_str(&u.hint);
        }
        out.push('\n');
        out.push_str(EMPTY_SCREEN);
        return Ok(out);
    }
    if let Some(u) = &r.untouched {
        out.push_str(&format!("\nhint: None of the last {} taps changed the screen. The Simulator may not deliver touches. Run `phonedriver doctor --device {}` to check.", u.taps, u.device));
    } else if let Some(n) = r.unchanged_repeats {
        out.push_str(&format!("\nhint: This action changed nothing {n} times in a row. Do not repeat the action. Run `phonedriver snapshot` or `phonedriver screen capture` to check the screen. Then choose another target. A person can also run `phonedriver bug --html`."));
    } else if let Some(why) = &r.nochange {
        if let Some(hint) = why.hint().filter(|_| r.settled) {
            out.push_str("\nhint: ");
            out.push_str(&hint);
        }
    } else if redrawn && net.is_empty() && taps(&r.summary) {
        out.push('\n');
        out.push_str(REDRAWN);
    } else if r.settled
        && !r.changed
        && matches!(r.summary.as_str(), "pressed landscape" | "pressed portrait")
    {
        out.push_str("\nhint: The screen did not rotate. The screen was already in that orientation, or the app supports only one orientation. iPhone Home Screen and most launchers are examples. Run `phonedriver snapshot` to check the screen.");
    } else if r.settled && !r.changed && r.summary == "pressed lock" {
        out.push_str("\nhint: A locked screen shows nothing to read. The next action wakes the screen. Run `phonedriver screen capture` to see the picture.");
    } else if r.settled && !r.changed && !r.animating.is_empty() {
        out.push_str("\nhint: Nothing changed outside the moving region. Changes inside that region are not watched. Run `phonedriver screen capture` to see the picture.");
    } else if r.settled && !r.changed && net.is_empty() && taps(&r.summary) {
        out.push_str("\nhint: Nothing changed. The tap may have missed, or the app may still be working. Only content that the element list does not show may have changed, such as a web checkbox. Run `phonedriver snapshot` or `phonedriver screen capture` to check the screen before you tap again.");
    } else if r.settled
        && !r.changed
        && net.is_empty()
        && !matches!(
            r.summary.as_str(),
            "screen settled" | "keyboard already hidden"
        )
    {
        out.push_str(
            "\nhint: Nothing changed on the screen. Run `phonedriver screen capture` to see the picture.",
        );
    }
    if let Some(u) = &r.unverified {
        out.push_str("\nhint: ");
        out.push_str(&u.hint);
    }
    Ok(out)
}
