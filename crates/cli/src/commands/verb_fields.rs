use super::*;
use clap::Args;

// Each verb's fields are their own struct, so clap derives one small function per verb (D1114).

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct CheckpointVerb {
    /// A name for the checkpoint (letters, digits, `-`, `_`, `.`), or `save`, `rewind` or `rm` and a name, or
    /// `list`.
    pub(crate) args: Vec<String>,
    /// The app whose data is saved: its name or id.
    #[arg(long)]
    pub(crate) app: Option<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct LayoutVerb {
    /// Return a flat list of nodes instead of a tree.
    #[arg(long)]
    pub(crate) flat: bool,
    /// Return the full tree, including non-interactive and hidden elements.
    #[arg(long)]
    pub(crate) full: bool,
    /// Do not wait for Android's UI to be idle before reading the layout.
    #[arg(long)]
    pub(crate) no_idle: bool,
    /// Pretty-print the returned JSON.
    #[arg(short = 'p', long)]
    pub(crate) pretty: bool,
    /// Write the layout to this file, or to `layout.json` inside this directory. If omitted, print it.
    #[arg(short = 'o', long, value_name = "PATH")]
    pub(crate) output: Option<PathBuf>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ScreenVerb {
    #[command(subcommand)]
    pub(crate) command: ScreenCommand,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ScreenCaptureVerb {
    /// Detect and label UI elements on the screenshot with numbered bounding boxes (`#0`, `#1`, and so on).
    #[arg(short = 'a', long)]
    pub(crate) annotate: bool,
    /// Write the screenshot to this file, or to `screenshot.png` inside this directory. The default is
    /// `screenshot.png` in the current directory.
    #[arg(short = 'o', long, value_name = "PATH")]
    pub(crate) output: Option<PathBuf>,
    /// Used with `--annotate`. Weak threshold (`0` to `1`) for edge detection (default: 0.05).
    #[arg(long = "edge-thresh-weak", default_value_t = 0.05)]
    pub(crate) edge_thresh_weak: f32,
    /// Used with `--annotate`. Strong threshold (`0` to `1`) for edge detection (default: 0.1).
    #[arg(long = "edge-thresh-strong", default_value_t = 0.1)]
    pub(crate) edge_thresh_strong: f32,
    /// Used with `--annotate`. Minimum shape area in dp² before feature detection (default: 10.0).
    #[arg(long = "min-area", default_value_t = 10.0)]
    pub(crate) min_area: f64,
    /// Used with `--annotate`. Minimum ratio of a shape's area to its bounding box (default: 0.2).
    #[arg(long = "min-rect", default_value_t = 0.2)]
    pub(crate) min_rect: f64,
    /// Used with `--annotate`. Minimum shape roundness (default: 0.2).
    #[arg(long = "min-round", default_value_t = 0.2)]
    pub(crate) min_round: f64,
    /// Used with `--annotate`. Minimum parent feature area in dp² required to keep nested child features
    /// (default: 1000.0).
    #[arg(long = "min-nested-area", default_value_t = 1000.0)]
    pub(crate) min_nested_area: f64,
    /// Used with `--annotate`: MIN_EUCLIDEAN or MIN_ANISOTROPIC.
    #[arg(long = "distance", default_value = "MIN_EUCLIDEAN")]
    pub(crate) distance: String,
    /// Used with `--annotate`: GREEDY or FH.
    #[arg(long = "features", default_value = "FH")]
    pub(crate) features: String,
    /// Used with `--annotate`. Grouping threshold for the feature algorithm (default: 15).
    #[arg(long = "threshold", default_value_t = 15.0)]
    pub(crate) threshold: f64,
    /// Output intermediate feature detection steps for parameter tuning.
    #[arg(long)]
    pub(crate) debug: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ScreenResolveVerb {
    /// A screenshot captured with `screen capture --annotate`.
    #[arg(long, value_name = "PATH")]
    pub(crate) screenshot: PathBuf,
    /// The string to substitute coordinates into.
    #[arg(long, value_name = "STRING")]
    pub(crate) string: String,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct TapVerb {
    /// `@ref` from a snapshot, `#id` (quoted in a shell: `'#share'`), `x,y` in screen coordinates (Android physical pixels, iOS points), or the text of the element.
    pub(crate) target: String,
    /// With a text target, only an element with this role (`button`, `cell`, `textbox`, ...).
    #[arg(long)]
    pub(crate) role: Option<String>,
    /// Tap this many times, 80 ms apart.
    #[arg(long)]
    pub(crate) count: Option<u32>,
    /// Hold the press for this many milliseconds.
    #[arg(long)]
    pub(crate) long: Option<u32>,
    /// The tap opens a date or time picker: set it to this date (`2026-12-18`) or time (`19:45`, 24-hour), read it back and confirm.
    #[arg(long)]
    pub(crate) select: Option<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct DragVerb {
    /// Where the finger goes down.
    pub(crate) from: String,
    /// Where it lifts.
    pub(crate) to: String,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct PinchVerb {
    /// `out` zooms in, `in` zooms out.
    #[arg(value_parser = ["in", "out"])]
    pub(crate) direction: String,
    /// The center of the pinch: `@ref`, `x,y` or text. Default is the middle of the screen.
    #[arg(long)]
    pub(crate) at: Option<String>,
    /// How far apart the fingers end (out) or start (in), as a share of the screen's shorter side; default 0.5.
    #[arg(long)]
    pub(crate) distance: Option<f32>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct LaunchVerb {
    /// The app's name, package or bundle id; `phonedriver apps` lists them.
    pub(crate) app: String,
    /// Grant these runtime permissions first, so their dialog never appears: `notifications`, `camera`,
    /// `location`, or a full name such as `android.permission.CAMERA` (Android); `photos`, `location` and the other
    /// `simctl privacy` services (Simulator).
    #[arg(long, value_delimiter = ',')]
    pub(crate) grant: Vec<String>,
    /// Stop the app first, so it opens on its first screen instead of where it was left.
    #[arg(long)]
    pub(crate) restart: bool,
    /// Start the app's launcher shortcut of this name instead, as `launch` lists them under `jumps` (Android).
    #[arg(long, value_name = "NAME", conflicts_with = "path")]
    pub(crate) jump: Option<String>,
    /// Go down this saved path of the app (`paths/<app id>/<NAME>.steps`, which `launch` lists) and answer with
    /// the screen it arrives on.
    #[arg(long, value_name = "NAME")]
    pub(crate) path: Option<String>,
    /// A value for a blank of the path, as `replay --var`.
    #[arg(long = "var", value_name = "NAME=VALUE", value_parser = parse_var, requires = "path")]
    pub(crate) vars: Vec<(String, String)>,
    /// Start a debuggable Jetpack Compose app again with phonedriver's reader in it, so `snapshot --source` and
    /// `where` name each Compose element's file and line (Android 10 or later). Refused in 0.2.0: Compose source
    /// lines are not in this release.
    #[arg(long, conflicts_with_all = ["jump", "path"])]
    pub(crate) source: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct OpenVerb {
    /// The link, such as `https://example.com` or `myapp://item/3`.
    pub(crate) url: String,
    /// Open it in this app (name or id) instead of the default handler.
    #[arg(long)]
    pub(crate) app: Option<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct AppsVerb {
    /// What to do to an app. Omit it to list apps.
    #[arg(value_parser = ["install", "stop", "clear", "uninstall", "grant", "revoke", "notify"])]
    pub(crate) action: Option<String>,
    /// The app file to install (on the daemon's machine), or the app to act on.
    pub(crate) target: Option<String>,
    /// For `grant` and `revoke`: `notifications`, `camera`, `location`, or a full name such as
    /// `android.permission.CAMERA` (Android); `photos`, `location` and the other `simctl privacy` services
    /// (Simulator). For `notify`: the push notification as one JSON argument, such as
    /// `'{"aps":{"alert":"Hi"}}'`.
    pub(crate) permissions: Vec<String>,
    /// For `notify`: read the push notification's JSON from this file instead.
    #[arg(long, value_name = "PATH")]
    pub(crate) file: Option<std::path::PathBuf>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct SwipeVerb {
    /// Where the finger moves.
    #[arg(value_parser = DIRECTIONS)]
    pub(crate) direction: String,
    /// Start the drag at this element or point: `@ref`, `x,y` or text.
    #[arg(long)]
    pub(crate) from: Option<String>,
    /// Share of the screen to cross, 0 to 1; the default is 0.5.
    #[arg(long)]
    pub(crate) distance: Option<f32>,
    /// Drag quickly, which lets a list fling.
    #[arg(long)]
    pub(crate) fast: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ScrollVerb {
    /// Which way more content should show.
    #[arg(value_parser = DIRECTIONS)]
    pub(crate) direction: String,
    /// The element to scroll: `@ref` or text. The default is the largest scrollable one.
    #[arg(long, alias = "in")]
    pub(crate) within: Option<String>,
    /// Keep scrolling until this text (`A|B` for either) or `@ref` is on screen.
    #[arg(long)]
    pub(crate) until: Option<String>,
    /// Give up after this many scrolls (the default is 30).
    #[arg(long)]
    pub(crate) max: Option<u32>,
    /// Keep scrolling and print every row of the list, up to this many (100 when no number is given).
    #[arg(long, num_args = 0..=1, default_missing_value = "100", conflicts_with = "until")]
    pub(crate) collect: Option<u32>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct FindVerb {
    /// The text to look for; `A|B` finds either.
    pub(crate) text: String,
    /// Only elements with this role, such as `button` or `cell`.
    #[arg(long)]
    pub(crate) role: Option<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct TypeVerb {
    /// The text. Leave it out with `--secret`.
    pub(crate) text: Option<String>,
    /// Tap this field first: `@ref`, `x,y` or the field's text.
    #[arg(long)]
    pub(crate) into: Option<String>,
    /// How to enter it: `paste` (fast), `set` (replace the field's value) or `keys` (one key at a time).
    #[arg(long, value_parser = ["paste", "set", "keys"])]
    pub(crate) mode: Option<String>,
    /// Press enter after the text.
    #[arg(long)]
    pub(crate) submit: bool,
    /// With `--into`, add to the field's text instead of replacing it.
    #[arg(long)]
    pub(crate) append: bool,
    /// Read the text from stdin or PHONEDRIVER_SECRET and keep it out of logs and traces.
    #[arg(long)]
    pub(crate) secret: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ClearVerb {
    /// `@ref`, `x,y` or the field's text.
    pub(crate) target: String,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ShellVerb {
    /// The command, such as `cmd uimode night yes`. Leave it out with `--secret`.
    pub(crate) command: Option<String>,
    /// Keep only output lines containing one of these words, separated by `|`, ignoring case.
    #[arg(long)]
    pub(crate) grep: Option<String>,
    /// Keep this many lines of output (default 40, 0 keeps all).
    #[arg(long)]
    pub(crate) head: Option<usize>,
    /// Kill the command after this many seconds (default 30, at most 600).
    #[arg(long)]
    pub(crate) time_limit: Option<u64>,
    /// Read the command from stdin or PHONEDRIVER_SECRET and keep it out of logs and traces.
    #[arg(long)]
    pub(crate) secret: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct SaveVerb {
    /// Where to write the steps, one JSON object a line.
    pub(crate) file: PathBuf,
    /// Save the steps of two or more devices as one scene, in the order they were done, each step naming who
    /// did it: `--as alice=emulator-5554 --as bob=emulator-5558`. Experimental.
    #[arg(long = "as", value_name = "NAME=DEVICE", value_parser = crate::scene::parse_person)]
    pub(crate) people: Vec<(String, String)>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ReplayVerb {
    /// The steps file.
    pub(crate) file: PathBuf,
    /// Start at this step (1 is the first), after doing the one before it yourself.
    #[arg(long, default_value_t = 1)]
    pub(crate) from: usize,
    /// Compare the screen after each step with the screenshot this folder keeps for it, and stop at the first
    /// whose text changed. A step with no screenshot there keeps its own. The status bar and a Simulator's home indicator are left out.
    #[arg(long, value_name = "DIR")]
    pub(crate) screens: Option<PathBuf>,
    /// A value for `{{name}}` in the file's text, such as `--var user=ada`; repeat it for more. `{{run}}` is a
    /// short id new in every replay. A variable is not a secret: a secret is read from the environment variable
    /// the file names (`PHONEDRIVER_SECRET_1`, ...).
    #[arg(long = "var", value_name = "NAME=VALUE", value_parser = parse_var)]
    pub(crate) vars: Vec<(String, String)>,
    /// Run on another build of an app than the one the file was saved on, which it otherwise refuses.
    #[arg(long)]
    pub(crate) any_build: bool,
    /// Stop after this step.
    #[arg(skip)]
    pub(crate) until: Option<usize>,
    /// Go on after a failed assertion and report every one that failed (the exit code is 6), where it stops at
    /// the first.
    #[arg(long)]
    pub(crate) keep_going: bool,
    /// When the control a step names is gone, find it by where it sat between its neighbours and say what was
    /// found; it refuses a control of another kind, one that spends or deletes, and a choice between two.
    #[arg(long)]
    pub(crate) heal: bool,
    /// With `--heal`: write the healed steps back to the file, once every step of the run has passed.
    #[arg(long, requires = "heal")]
    pub(crate) write: bool,
    /// The device of each person a scene's steps name, such as `--as alice=emulator-5554`; repeat it for each.
    /// Experimental.
    #[arg(long = "as", value_name = "NAME=DEVICE", value_parser = crate::scene::parse_person)]
    pub(crate) people: Vec<(String, String)>,
    /// Give a person of the scene an Android user of their own for this run, with these apps, on the lane `--as`
    /// gives them, such as `--profile bob=com.example.chat`. It is removed when the run ends. Experimental.
    #[arg(long = "profile", value_name = "NAME=PACKAGE[,PACKAGE]", value_parser = crate::profile::parse)]
    pub(crate) profiles: Vec<(String, Vec<String>)>,
    /// Pin the environment this file holds for the run (`phonedriver env`) instead of the `.env` file beside the
    /// steps, and put it back afterwards.
    #[arg(long, value_name = "FILE")]
    pub(crate) env: Option<PathBuf>,
    /// Leave the `.env` file beside the steps alone: run on the device as it is.
    #[arg(long)]
    pub(crate) no_env: bool,
    /// Shake the run on an Android emulator or an iOS Simulator: between steps, a rotation, the app sent to the
    /// background and back, its process killed in the background and the app brought back, a low-memory signal,
    /// a notification, or three seconds without network, chosen by this seed (`--chaos 7`, or `--chaos 7:50`
    /// for an interruption in half of the gaps; 30 percent otherwise). A Simulator has no low-memory signal and
    /// no network of its own, so those two are skipped there and the reply says so. The same seed shakes the
    /// same places. The reply names the interruptions and the step that broke. A step that spends money or
    /// deletes is never interrupted before it.
    #[arg(long, value_name = "SEED[:PERCENT]")]
    pub(crate) chaos: Option<String>,
    /// Run once for each test persona and say how each went (`edge-unicode,rtl-arabic`): a persona is a fixed
    /// set of values that fill the file's `{{name}}`, `{{first}}`, `{{last}}`, `{{email}}`, `{{phone}}`,
    /// `{{username}}`, `{{birthday}}`, `{{address}}`, `{{city}}`, `{{zip}}`, `{{company}}` and `{{bio}}`. The
    /// personas are edge-unicode, rtl-arabic, long-names, leap-day and invalid-email. A `--var` beats a persona's
    /// value.
    #[arg(long, value_name = "PERSONA", value_delimiter = ',')]
    pub(crate) persona: Vec<String>,
    /// A condition held after every step, such as `--invariant no-text:Error`; repeat it for more. It is
    /// `text:TEXT`, `no-text:TEXT`, `screen:TEXT`, `audit`, `net-clean`, `perf:LIMIT[,LIMIT]` (as `assert perf`,
    /// each step's frames counted from before it) or `storage:CHECK[,CHECK]` (as `assert storage`, against the
    /// session's baseline, else one taken before the first step). The first that does not hold stops the replay
    /// and names the step.
    #[arg(long = "invariant", value_name = "SPEC", value_parser = crate::assertion::invariant)]
    pub(crate) invariants: Vec<crate::assertion::Invariant>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct TeachVerb {
    /// The steps file: `internet` saves `internet.steps`; `paths/<app id>/<name>.steps` saves a path of that app.
    #[arg(required_unless_present = "stop")]
    pub(crate) file: Option<PathBuf>,
    /// Open this app on its first screen before watching, so the flow starts there and replays from anywhere.
    #[arg(long)]
    pub(crate) app: Option<String>,
    /// End the teaching on the device; the shell that began it saves the steps.
    #[arg(long, conflicts_with_all = ["file", "app"])]
    pub(crate) stop: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct RecordVerb {
    /// What to do: `start` or `stop`.
    #[arg(value_parser = ["start", "stop"])]
    pub(crate) action: String,
    /// With `start`: write the video to this path on the daemon's machine instead of under its `tmp` folder.
    #[arg(short, long)]
    pub(crate) output: Option<PathBuf>,
    /// With `start`: hand the video back at this constant frame rate, 1 to 60. Above 30 an Android device's stream
    /// is asked for that many too.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=60))]
    pub(crate) fps: Option<u32>,
    /// With `start`: draw a ripple where each tap went, in a 60 fps copy unless `--fps` says otherwise.
    #[arg(long)]
    pub(crate) ripples: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct SettingVerb {
    /// What to do: `find`, `get`, `set`, `open` or `restore`.
    #[arg(value_parser = ["find", "get", "set", "open", "restore"])]
    pub(crate) action: String,
    /// Words to look for, the key, keys each followed by its new value, the screen's key, or the keys to restore.
    #[arg(required_if_eq_any = [("action", "find"), ("action", "get"), ("action", "set"), ("action", "open")])]
    pub(crate) args: Vec<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct PressVerb {
    /// The key or button.
    pub(crate) key: String,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct BatchVerb {
    /// One command line per step, in quotes.
    pub(crate) steps: Vec<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct BugVerb {
    /// The page to write, or a folder to write it in; `bug-<date>-<time>.html` (UTC) in the current folder by default.
    /// The steps file goes beside it.
    #[arg(short, long)]
    pub(crate) output: Option<PathBuf>,
    /// Print the report as Markdown with the steps in it, and write nothing.
    #[arg(long, conflicts_with_all = ["html", "text"])]
    pub(crate) md: bool,
    /// Write the page, which `bug` does without this too.
    #[arg(long, conflicts_with = "text")]
    pub(crate) html: bool,
    /// Print only the text to paste into an issue and write no page; the steps file it names is written, and
    /// where is said on stderr.
    #[arg(long)]
    pub(crate) text: bool,
    /// Keep only the last N steps in the steps file.
    #[arg(long, value_name = "N", value_parser = at_least_one)]
    pub(crate) last: Option<usize>,
    /// Also write the kept video, about the last 30 s of the screen, to PATH: `.mp4`, or `.h264` for the raw stream.
    #[arg(long, value_name = "PATH", conflicts_with = "md")]
    pub(crate) video: Option<PathBuf>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct DaemonVerb {
    #[command(subcommand)]
    pub(crate) command: Option<DaemonCommand>,
    /// Run detached from the terminal; the CLI starts the daemon this way when none is running.
    #[arg(long)]
    pub(crate) detach: bool,
    /// Keep observation text and text targets in the trace files.
    #[arg(long, env = "PHONEDRIVER_TRACE_FULL", value_parser = BoolishValueParser::new())]
    pub(crate) trace_full: bool,
    /// Keep a copy of every screenshot next to the trace file.
    #[arg(long, env = "PHONEDRIVER_TRACE_SCREENS", value_parser = BoolishValueParser::new())]
    pub(crate) trace_screens: bool,
    /// The host's side of the farm: speak the daemon's protocol on stdin and stdout, for `ssh host phonedriver daemon --stdio`.
    #[arg(long, conflicts_with = "detach")]
    pub(crate) stdio: bool,
    /// With `--stdio`: set NAME=VALUE for the daemon it starts (`phonedriver.toml` names them).
    #[arg(long, requires = "stdio", value_name = "NAME=VALUE")]
    pub(crate) env: Vec<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct FarmVerb {
    #[command(subcommand)]
    pub(crate) command: FarmCommand,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct DoctorVerb {
    /// Also probe physical phones and tablets, which are otherwise only listed. A device another live session holds is still left alone unless `--device` names it.
    #[arg(long)]
    pub(crate) all_devices: bool,
    /// Download Google's Android Platform-Tools (adb) when no adb is installed. Running it accepts Google's Android SDK License Agreement for the person, so an agent asks them first.
    #[arg(long)]
    pub(crate) install_adb: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct WifiVerb {
    #[command(subcommand)]
    pub(crate) command: WifiCommand,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct InitVerb {
    /// Print what would be done and change nothing.
    #[arg(long)]
    pub(crate) dry_run: bool,
    /// Stop after the agents; do not run the doctor checks.
    #[arg(long)]
    pub(crate) register_only: bool,
    /// Also put the skill (what `phonedriver skill` prints) where each agent found reads a person's own skills.
    #[arg(long)]
    pub(crate) skill: bool,
    /// Take out what `init` and `start` put in each agent: the server entry, and the skill if its text is this version's. Anything else is left and named.
    #[arg(long, conflicts_with_all = ["skill", "register_only"])]
    pub(crate) remove: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct StartVerb {
    /// Answer yes to the questions that are safe to answer for the person (see docs/reference.md); never to a download.
    #[arg(long)]
    pub(crate) yes: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct LiveVerb {
    /// The port to listen on, on 127.0.0.1. By default one the system picks.
    #[arg(long, default_value_t = 0)]
    pub(crate) port: u16,
    /// Let a click on a desktop notification open this page: its address, key and all, is kept in an owner-only file
    /// under phonedriver's home while this runs.
    #[arg(long)]
    pub(crate) notify_link: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct IosVerb {
    #[command(subcommand)]
    pub(crate) command: IosCommand,
}

fn at_least_one(s: &str) -> Result<usize, String> {
    match s.parse::<usize>() {
        Ok(0) => Err("0 is not in 1..".to_string()),
        Ok(n) => Ok(n),
        Err(e) => Err(e.to_string()),
    }
}
