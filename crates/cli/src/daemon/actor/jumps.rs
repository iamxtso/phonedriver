use phonedriver_core::device::{App, Device, Shortcut};
use phonedriver_core::error::Error;
use phonedriver_core::render::{one_line, quote};
use phonedriver_core::text::fold;

/// How many names the `jumps:` line prints before it says how many more there are.
const LISTED: usize = 5;

/// The order a launcher lists them in: the manifest's before the ones the app set while it ran, each by rank.
fn ordered(mut all: Vec<Shortcut>) -> Vec<Shortcut> {
    all.sort_by_key(|s| (!s.manifest, s.rank));
    all
}

fn startable(all: &[Shortcut]) -> Vec<String> {
    all.iter()
        .filter(|s| s.enabled)
        .map(|s| one_line(&s.name).into_owned())
        .collect()
}

pub(super) fn line(all: Vec<Shortcut>) -> Option<String> {
    let names = startable(&ordered(all));
    if names.is_empty() {
        return None;
    }
    let mut line = format!("jumps: {}", names[..names.len().min(LISTED)].join(" · "));
    if names.len() > LISTED {
        line.push_str(&format!(" · {} more", names.len() - LISTED));
    }
    Some(line)
}

/// The shortcut of `app` that `wanted` names by its short label, else its long one, read from the device now.
pub(super) async fn find(device: &dyn Device, app: &App, wanted: &str) -> Result<Shortcut, Error> {
    let refused = |detail: String| Error::Refused { detail };
    let Some(all) = device.shortcuts(&app.id).await? else {
        return Err(refused(
            "`--jump` starts an app shortcut, which only Android offers: iOS gives no way to list or start another app's shortcuts from a computer. Launch the app and tap".into(),
        ));
    };
    let all = ordered(all);
    let name = one_line(&app.name);
    let is = |label: &str| fold(label) == fold(wanted);
    let mut found: Vec<&Shortcut> = all.iter().filter(|s| is(&s.name)).collect();
    if found.is_empty() {
        found = all
            .iter()
            .filter(|s| s.long.as_deref().is_some_and(is))
            .collect();
    }
    let s = match found[..] {
        [one] => one,
        [] => {
            let names = startable(&all);
            return Err(refused(if names.is_empty() {
                format!("{name} lists no shortcuts that can be started: launch {name} and tap")
            } else {
                format!(
                    "{name} has no shortcut {}. It lists: {}",
                    quote(wanted),
                    names.join(" · ")
                )
            }));
        }
        _ => {
            let longs: Vec<String> = found
                .iter()
                .filter_map(|s| s.long.as_deref().map(quote))
                .collect();
            return Err(refused(format!(
                "{} shortcuts of {name} are called {}: name one by its long label: {}",
                found.len(),
                quote(wanted),
                longs.join(", ")
            )));
        }
    };
    if !s.enabled {
        let why = s
            .message
            .as_deref()
            .map_or_else(String::new, |m| format!(": {}", one_line(m)));
        return Err(refused(format!(
            "the shortcut {} of {name} is disabled{why}. Launch {name} and tap",
            quote(&s.name)
        )));
    }
    Ok(s.clone())
}
