use super::*;

pub(super) async fn act_verb(
    client: &mut Client,
    verb: Verb,
    secret: Option<String>,
    g: &Globals,
) -> Result<String, Failure> {
    let with = |params: Value| on_device(g, params);
    let act = |action: Value| act_params(g, action);
    match verb {
        verb @ (Verb::Tap(..)
        | Verb::Swipe(..)
        | Verb::Drag(..)
        | Verb::Pinch(..)
        | Verb::Scroll(..)
        | Verb::Launch(..)
        | Verb::Open(..)
        | Verb::Type(..)
        | Verb::Clear(..)
        | Verb::Press(..)
        | Verb::Back
        | Verb::Home) => {
            let action = step_json(&verb, secret.as_deref())?;
            let r = client.call("act", act(action)).await?;
            let mut shown = show_action(&r, g.json)?;
            if matches!(verb, Verb::Launch(..))
                && !g.json
                && let Some(app) = r["observation"]["header"]["app"]["id"].as_str()
                && let Some(line) = paths::listed(g.folder.as_deref().unwrap_or(".".as_ref()), app)
            {
                shown.push('\n');
                shown.push_str(&line);
            }
            if let Verb::Launch(LaunchVerb {
                app, jump: None, ..
            }) = &verb
                && !g.json
                && !g.mcp
                && let Ok(jumps) = client.call("jumps", with(json!({"app": app}))).await
                && let Some(line) = jumps["line"].as_str()
            {
                shown.push('\n');
                shown.push_str(line);
            }
            Ok(shown)
        }
        Verb::Shell(ShellVerb {
            command,
            grep,
            head,
            time_limit,
            secret: is_secret,
        }) => {
            let command = secret.or(command).unwrap_or_default();
            let mut p = json!({"command": command, "settle": !g.no_settle, "secret": is_secret});
            if let Some(v) = grep {
                p["grep"] = json!(v);
            }
            if let Some(v) = head {
                p["head"] = json!(v);
            }
            if let Some(v) = time_limit {
                p["time_limit_s"] = json!(v);
            }
            if let Some(t) = g.timeout {
                p["timeout_ms"] = json!(t);
            }
            if let Some(t) = g.expect_change {
                p["expect_change_ms"] = json!(t);
            }
            let r = client.call("shell", with(p)).await?;
            show_shell(&r, g.json)
        }
        Verb::Batch(BatchVerb { steps }) => {
            let steps = steps
                .iter()
                .enumerate()
                .map(|(i, line)| {
                    parse_step_line(line)
                        .map_err(|why| Failure::Local(crate::wire::refused_step(i + 1, &why)))
                })
                .collect::<Result<Vec<_>, _>>()?;
            run_batch(client, steps, g, &Earlier::default()).await
        }
        _ => unreachable!("execute_verb sends only act verbs here"),
    }
}
