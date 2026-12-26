use super::*;

/// Groups used by `--help`. Every top-level verb appears once.
const COMMAND_GROUPS: &[(&str, &[&str])] = &[
    ("read the screen", &["screen", "snapshot", "find"]),
    (
        "touch, type and press",
        &[
            "tap", "swipe", "scroll", "drag", "pinch", "type", "clear", "press",
        ],
    ),
    ("open and manage apps", &["apps", "launch", "open"]),
    (
        "manage devices and sessions",
        &[
            "devices",
            "paths",
            "setting",
            "shell",
            "checkpoint",
            "release",
        ],
    ),
    (
        "save and replay runs",
        &["save", "replay", "teach", "batch", "record"],
    ),
    ("check and diagnose", &["doctor", "perf", "bug"]),
    ("set up a machine", &["init", "start", "wifi", "ios"]),
    ("run services and hosts", &["daemon", "mcp", "live", "farm"]),
    ("help and version", &["skill", "version"]),
];

pub(super) fn usage() -> String {
    "usage: phonedriver <command>\n\nrun `phonedriver --help` for the command list and options"
        .to_string()
}

pub(super) const AFTER_HELP: &str = "Examples:
  phonedriver snapshot
  phonedriver tap \"Dark theme\"
  phonedriver screen capture --annotate
  phonedriver replay flow.steps

Exit codes:
  0  done
  1  failed (the message says why)
  2  invalid command line
  3  person must act on the device (unlock, trust or allow)
  4  no matching device, or it was disconnected
  6  assertion failed

Docs: https://github.com/iamxtso/phonedriver/blob/main/docs/reference.md";

/// How the refusal of a replay on another build ends.
pub(crate) const ANOTHER_BUILD: &str = "its screens may differ";

#[derive(Parser)]
#[command(
    name = "phonedriver",
    version,
    disable_help_subcommand = true,
    after_help = AFTER_HELP
)]
pub struct Cli {
    /// Device id or name (default: only connected device).
    #[arg(long, global = true, env = "PHONEDRIVER_DEVICE")]
    pub(super) device: Option<String>,
    /// Session name.
    #[arg(
        long,
        global = true,
        env = "PHONEDRIVER_SESSION",
        default_value = "default"
    )]
    pub(super) session: String,
    /// Print the result as JSON.
    #[arg(long, global = true)]
    pub(super) json: bool,
    /// Do not wait for the screen to settle after the action.
    #[arg(long, global = true)]
    pub(super) no_settle: bool,
    /// Screen settle timeout in ms (default 5000).
    #[arg(long, global = true, value_name = "MS")]
    pub(super) timeout: Option<u64>,
    /// First-change timeout in ms (default 500).
    #[arg(long, global = true, value_name = "MS")]
    pub(super) expect_change: Option<u64>,
    /// Standing order, repeatable (dismiss:TEXT, alerts:*, net).
    #[arg(long, global = true, action = clap::ArgAction::Append, value_name = "ORDER")]
    pub(super) expect: Vec<String>,
    /// Android display: main (default) or hidden.
    #[arg(
        long,
        global = true,
        env = "PHONEDRIVER_DISPLAY",
        value_parser = ["main", "hidden"],
        default_value = "main",
        hide_default_value = true,
        hide_possible_values = true
    )]
    pub(super) display: String,
    #[command(subcommand)]
    pub(super) command: Option<Verb>,
}

pub(super) const UNUSED_GLOBALS: &[(&str, &[&str])] = &[
    (
        "devices",
        &[
            "session",
            "no_settle",
            "timeout",
            "expect_change",
            "display",
        ],
    ),
    ("snapshot", &["expect_change"]),
    ("screen", &["no_settle", "timeout", "expect_change"]),
    ("apps", &["no_settle", "timeout", "expect_change"]),
    ("find", &["no_settle", "timeout", "expect_change"]),
    ("perf", &["no_settle", "timeout", "expect_change"]),
    ("checkpoint", &["no_settle", "timeout", "expect_change"]),
    ("record", &["no_settle", "timeout", "expect_change"]),
    ("save", &["no_settle", "timeout", "expect_change"]),
    ("teach", &["no_settle", "timeout", "expect_change"]),
    ("bug", &["no_settle", "timeout", "expect_change"]),
    ("release", &["no_settle", "timeout", "expect_change"]),
    (
        "init",
        &[
            "session",
            "json",
            "no_settle",
            "timeout",
            "expect_change",
            "display",
        ],
    ),
    ("live", ALL_GLOBALS),
    ("daemon", ALL_GLOBALS),
    ("farm", ALL_GLOBALS),
    (
        "doctor",
        &[
            "session",
            "no_settle",
            "timeout",
            "expect_change",
            "display",
        ],
    ),
    (
        "start",
        &["json", "no_settle", "timeout", "expect_change", "display"],
    ),
    (
        "wifi",
        &[
            "session",
            "json",
            "no_settle",
            "timeout",
            "expect_change",
            "display",
        ],
    ),
    (
        "mcp",
        &[
            "session",
            "json",
            "no_settle",
            "timeout",
            "expect_change",
            "display",
        ],
    ),
    ("skill", ALL_GLOBALS),
    ("version", ALL_GLOBALS),
    (
        "ios",
        &[
            "session",
            "json",
            "no_settle",
            "timeout",
            "expect_change",
            "display",
        ],
    ),
];

/// The commands that read the call's `--expect`: screen actions and `save`, which writes orders into its steps.
pub(super) const TAKES_EXPECT: &[&str] = &[
    "tap", "drag", "pinch", "launch", "open", "swipe", "scroll", "type", "clear", "press", "batch",
    "replay", "save",
];

pub(super) const ALL_GLOBALS: &[&str] = &[
    "device",
    "session",
    "json",
    "no_settle",
    "timeout",
    "expect_change",
    "display",
];

pub(super) fn ignored_here(id: &'static str) -> clap::Arg {
    let long: &'static str = match id {
        "no_settle" => "no-settle",
        "expect_change" => "expect-change",
        "expect" => "expect",
        "device" => "device",
        "session" => "session",
        "json" => "json",
        "timeout" => "timeout",
        "display" => "display",
        _ => id,
    };
    let arg = clap::Arg::new(id).long(long).hide(true);
    match id {
        "json" | "no_settle" => arg.action(clap::ArgAction::SetTrue),
        "display" => arg.num_args(1).value_parser(["main", "hidden"]),
        "expect" => arg.num_args(1).action(clap::ArgAction::Append),
        "timeout" | "expect_change" => arg.num_args(1).value_parser(clap::value_parser!(u64)),
        _ => arg.num_args(1),
    }
}

pub(super) fn without_globals(cmd: clap::Command, unused: &[&'static str]) -> clap::Command {
    let existing: Vec<String> = cmd
        .get_arguments()
        .map(|a| a.get_id().as_str().to_string())
        .collect();
    let added = unused
        .iter()
        .filter(|id| !existing.iter().any(|e| e == **id))
        .map(|id| ignored_here(id));
    cmd.args(added)
        .mut_subcommands(|sub| without_globals(sub, unused))
}

/// The root help groups one command per line with its one-line description, as git, gh and docker do.
fn root_command_help(cmd: &clap::Command) -> String {
    let mut out = String::from("Commands:");
    for (index, (heading, names)) in COMMAND_GROUPS.iter().enumerate() {
        if index == 0 {
            out.push_str(&format!("\n  {heading}"));
        } else {
            out.push_str(&format!("\n\n  {heading}"));
        }
        for name in *names {
            let about = cmd
                .get_subcommands()
                .find(|c| c.get_name() == *name)
                .and_then(|c| c.get_about())
                .map(ToString::to_string)
                .unwrap_or_default();
            out.push_str(&format!("\n    {name:<11} {about}"));
        }
    }
    out
}

/// Every help flag prints the compact one-line-per-option form, as Unix and cargo do.
fn compact_help(cmd: clap::Command) -> clap::Command {
    cmd.mut_arg("help", |a| {
        a.action(clap::ArgAction::HelpShort).help("Print help")
    })
    .mut_subcommands(compact_help)
}

/// The command line, with each global option left out of the help of the commands that ignore it. A command that
/// declares an option of the same name keeps clap from handing it the global one.
pub fn command() -> clap::Command {
    let mut cmd = <Cli as clap::CommandFactory>::command();
    for (verb, unused) in UNUSED_GLOBALS {
        cmd = cmd.mut_subcommand(*verb, |s| without_globals(s, unused));
    }
    let names: Vec<String> = cmd
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .filter(|n| !TAKES_EXPECT.contains(&n.as_str()))
        .collect();
    for name in names {
        cmd = cmd.mut_subcommand(name, |s| s.arg(ignored_here("expect")));
    }
    cmd = cmd.mut_subcommand("devices", |s| s.arg(clear_default_arg()));
    cmd.build();
    cmd = cmd.mut_subcommands(own_options_only);
    cmd = cmd.mut_subcommands(compact_help);
    let commands = root_command_help(&cmd);
    cmd.mut_subcommands(|s| s.hide(true))
        .override_usage("phonedriver [OPTIONS] <COMMAND>")
        .max_term_width(100)
        .before_help(commands)
        .help_template("{usage-heading} {usage}\n\n{before-help}{all-args}{after-help}")
}

/// The unused options that are refused when typed: each asks for something the command would not do. `--device` and
/// `--session` say where a call goes, and a wrapper adds them to every call. A command that touches no screen
/// ignores a standing order (decision D151).
pub(super) const REFUSED_WHEN_UNUSED: &[&str] =
    &["json", "no_settle", "timeout", "expect_change", "display"];

pub(super) fn typed_on_tree(m: &clap::ArgMatches, id: &str) -> bool {
    if m.try_contains_id(id).is_ok()
        && m.value_source(id) == Some(clap::parser::ValueSource::CommandLine)
    {
        return true;
    }
    m.subcommand()
        .is_some_and(|(_, sub)| typed_on_tree(sub, id))
}

pub(super) fn refuse_unused(matches: &clap::ArgMatches) -> Result<(), clap::Error> {
    let Some((verb, _)) = matches.subcommand() else {
        return Ok(());
    };
    let typed = UNUSED_GLOBALS
        .iter()
        .filter(|(v, _)| *v == verb)
        .flat_map(|(_, unused)| unused.iter())
        .filter(|id| REFUSED_WHEN_UNUSED.contains(id))
        .find(|id| typed_on_tree(matches, id));
    let Some(id) = typed else {
        return Ok(());
    };
    let instead = match (verb, *id) {
        ("doctor", "display") => "set PHONEDRIVER_DISPLAY for it",
        _ => "leave it out",
    };
    Err(command().error(
        clap::error::ErrorKind::UnknownArgument,
        format!(
            "`{verb}` does nothing with `--{}`: {instead}",
            id.replace('_', "-")
        ),
    ))
}

/// Runs the command line `command()` parsed.
pub fn start(matches: clap::ArgMatches) -> ExitCode {
    if let Err(e) = refuse_unused(&matches) {
        e.exit();
    }
    if let Some(("devices", devices)) = matches.subcommand()
        && devices.get_flag(CLEAR_DEFAULT)
    {
        return clear_default(&socket::roots(), matches.get_flag("json"));
    }
    run(<Cli as clap::FromArgMatches>::from_arg_matches(&matches).unwrap_or_else(|e| e.exit()))
}

pub(super) const CLEAR_DEFAULT: &str = "clear_default";

pub(super) fn clear_default_arg() -> clap::Arg {
    clap::Arg::new(CLEAR_DEFAULT)
        .long("clear-default")
        .action(clap::ArgAction::SetTrue)
        .help("Forget the device `start` saved as the default, marked `(default)` in the list")
}

pub(super) fn clear_default(
    home: &(impl phonedriver_core::home::Home + ?Sized),
    json: bool,
) -> ExitCode {
    match crate::start::forget(home) {
        Ok(was) => {
            match was {
                _ if json => println!("{}", json!({"cleared": was})),
                Some(id) => println!("ok forgot the saved default device {id}"),
                None => println!("ok no default device was saved"),
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: cannot forget the saved default device: {e}");
            ExitCode::from(1)
        }
    }
}

pub(super) const GLOBALS_POINTER: &str =
    "Run `phonedriver --help` for the global options that apply to every command.";

/// A command's help lists its own options. The copies of the global options clap puts on it are hidden: they
/// were 14 lines on every command.
pub(super) fn own_options_only(cmd: clap::Command) -> clap::Command {
    let after = match cmd.get_after_help() {
        Some(own) => format!("{own}\n\n{GLOBALS_POINTER}"),
        None => GLOBALS_POINTER.to_string(),
    };
    cmd.mut_args(|a| if a.is_global_set() { a.hide(true) } else { a })
        .mut_subcommands(own_options_only)
        .after_help(after)
}
