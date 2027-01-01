use super::*;
use clap::Args;

// Each verb's fields are their own struct, so clap derives one small function per verb (D1114).

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct CheckpointVerb {
    /// The action: `save`, `rewind`, `rm` or `list`.
    #[arg(value_parser = ["save", "rewind", "rm", "list"])]
    pub(crate) action: String,
    /// A checkpoint name with letters, digits, `-`, `_` or `.`. Use it with `save`, `rewind` or `rm`.
    pub(crate) name: Option<String>,
    /// The app whose data is saved, by name or id.
    #[arg(long)]
    pub(crate) app: Option<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct SnapshotVerb {
    /// Print only what changed since the last observation.
    #[arg(long)]
    pub(crate) diff: bool,
    /// Print only elements that you can tap, type into or scroll.
    #[arg(long)]
    pub(crate) interactive: bool,
    /// Print only this element's subtree. Keep its own text complete. Give an `@ref`.
    #[arg(long, alias = "in")]
    pub(crate) within: Option<String>,
    /// Stop the output after this many lines.
    #[arg(long)]
    pub(crate) max_lines: Option<usize>,
    /// With --json, include hidden and non-rendered nodes from the full tree.
    #[arg(long)]
    pub(crate) full: bool,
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
    /// Label UI elements on the screenshot with numbered boxes such as `#0` and `#1`.
    #[arg(short = 'a', long)]
    pub(crate) annotate: bool,
    /// Write the screenshot to this file or folder. A folder receives `screenshot.png`. The default is
    /// `screenshot.png` in the current folder.
    #[arg(short = 'o', long, value_name = "PATH")]
    pub(crate) output: Option<PathBuf>,
    /// With `--annotate`, set the weak edge threshold from 0 to 1. The default is 0.05.
    #[arg(long = "edge-thresh-weak", default_value_t = 0.05)]
    pub(crate) edge_thresh_weak: f32,
    /// With `--annotate`, set the strong edge threshold from 0 to 1. The default is 0.1.
    #[arg(long = "edge-thresh-strong", default_value_t = 0.1)]
    pub(crate) edge_thresh_strong: f32,
    /// With `--annotate`, set the minimum shape area in dp² before feature detection. The default is
    /// 10.0.
    #[arg(long = "min-area", default_value_t = 10.0)]
    pub(crate) min_area: f64,
    /// With `--annotate`, set the minimum ratio of a shape area to its bounding box. The default is
    /// 0.2.
    #[arg(long = "min-rect", default_value_t = 0.2)]
    pub(crate) min_rect: f64,
    /// With `--annotate`, set the minimum shape roundness. The default is 0.2.
    #[arg(long = "min-round", default_value_t = 0.2)]
    pub(crate) min_round: f64,
    /// With `--annotate`, set the minimum parent feature area in dp² to keep nested features. The
    /// default is 1000.0.
    #[arg(long = "min-nested-area", default_value_t = 1000.0)]
    pub(crate) min_nested_area: f64,
    /// With `--annotate`, use `MIN_EUCLIDEAN` or `MIN_ANISOTROPIC`.
    #[arg(long = "distance", default_value = "MIN_EUCLIDEAN")]
    pub(crate) distance: String,
    /// With `--annotate`, use `GREEDY` or `FH`.
    #[arg(long = "features", default_value = "FH")]
    pub(crate) features: String,
    /// With `--annotate`, set the grouping threshold for the feature algorithm. The default is 15.
    #[arg(long = "threshold", default_value_t = 15.0)]
    pub(crate) threshold: f64,
    /// Write intermediate feature detection images for parameter tuning.
    #[arg(long)]
    pub(crate) debug: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ScreenResolveVerb {
    /// An annotated screenshot from `screen capture --annotate`.
    #[arg(long, value_name = "PATH")]
    pub(crate) screenshot: PathBuf,
    /// The string in which to replace labels with coordinates.
    #[arg(long, value_name = "STRING")]
    pub(crate) string: String,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct TapVerb {
    /// A target: an `@ref` from a snapshot, an `#id`, a point `x,y` (or `x y` as two arguments) or the text of an
    /// element. Quote an `#id` in a shell, for example `'#share'`. On Android, `x,y` is in physical pixels. On iOS,
    /// it is in points.
    pub(crate) target: String,
    /// The y coordinate when a point is given as two arguments, for example `tap 1300 40`.
    #[arg(value_name = "Y")]
    pub(crate) y: Option<f32>,
    /// With a text target, match only an element with this role, such as `button`, `cell` or `textbox`.
    #[arg(long)]
    pub(crate) role: Option<String>,
    /// Tap this many times, with 80 ms between taps.
    #[arg(long)]
    pub(crate) count: Option<u32>,
    /// Hold the press for this many milliseconds.
    #[arg(long)]
    pub(crate) long: Option<u32>,
    /// Use this when the tap opens a date or time picker. Set the picker to this date, such as
    /// `2026-12-18`, or time, such as `19:45` in 24-hour form. Read the value back and confirm it.
    #[arg(long)]
    pub(crate) select: Option<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct DragVerb {
    /// The point where the finger goes down.
    pub(crate) from: String,
    /// The point where the finger lifts.
    pub(crate) to: String,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct PinchVerb {
    /// `out` zooms in. `in` zooms out.
    #[arg(value_parser = ["in", "out"])]
    pub(crate) direction: String,
    /// The center of the pinch: an `@ref`, a point `x,y` or text. The default is the middle of the
    /// screen.
    #[arg(long)]
    pub(crate) at: Option<String>,
    /// The distance between the fingers at the end for `out`, or at the start for `in`. It is a share
    /// of the screen's shorter side. The default is 0.5.
    #[arg(long)]
    pub(crate) distance: Option<f32>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct LaunchVerb {
    /// The app name, package or bundle id. `phonedriver apps` lists them.
    pub(crate) app: String,
    /// Grant these runtime permissions before the app opens, so their dialogs do not appear. Use
    /// `notifications`, `camera`, `location` or a full name such as `android.permission.CAMERA` on
    /// Android. On a Simulator, use `photos`, `location` or another `simctl privacy` service.
    #[arg(long, value_delimiter = ',')]
    pub(crate) grant: Vec<String>,
    /// Stop the app first. It then opens on its first screen instead of where it was left.
    #[arg(long)]
    pub(crate) restart: bool,
    /// Start the app's launcher shortcut with this name instead. On Android, `launch` lists the
    /// shortcuts as `jumps`.
    #[arg(long, value_name = "NAME", conflicts_with = "path")]
    pub(crate) jump: Option<String>,
    /// Run this saved path of the app and answer with the screen where it arrives. `paths/<app
    /// id>/<NAME>.steps` is a saved path. `launch` lists paths.
    #[arg(long, value_name = "NAME")]
    pub(crate) path: Option<String>,
    /// Set a value for a blank in the path. Use it as `replay --var`.
    #[arg(long = "var", value_name = "NAME=VALUE", value_parser = parse_var, requires = "path")]
    pub(crate) vars: Vec<(String, String)>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct OpenVerb {
    /// The link, such as `https://example.com` or `myapp://item/3`.
    pub(crate) url: String,
    /// Open the link in this app instead of the default handler. Give the app name or id.
    #[arg(long)]
    pub(crate) app: Option<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct AppsVerb {
    /// The app action. Leave it out to list apps.
    #[arg(value_parser = ["install", "stop", "clear", "uninstall", "grant", "revoke", "notify"])]
    pub(crate) action: Option<String>,
    /// The app file to install from the daemon's machine, or the app to act on.
    pub(crate) target: Option<String>,
    /// For `grant` and `revoke`, use `notifications`, `camera`, `location` or a full name such as
    /// `android.permission.CAMERA` on Android. On a Simulator, use `photos`, `location` or another
    /// `simctl privacy` service. For `notify`, give the push notification as one JSON argument, such as
    /// `'{"aps":{"alert":"Hi"}}'`.
    pub(crate) permissions: Vec<String>,
    /// For `notify`, read the push notification JSON from this file instead.
    #[arg(long, value_name = "PATH")]
    pub(crate) file: Option<std::path::PathBuf>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct SwipeVerb {
    /// The direction of the finger movement.
    #[arg(value_parser = DIRECTIONS)]
    pub(crate) direction: String,
    /// Start the drag at this element or point: an `@ref`, a point `x,y` or text.
    #[arg(long)]
    pub(crate) from: Option<String>,
    /// The share of the screen to cross, from 0 to 1. The default is 0.5.
    #[arg(long)]
    pub(crate) distance: Option<f32>,
    /// Drag quickly so a list can fling.
    #[arg(long)]
    pub(crate) fast: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ScrollVerb {
    /// The direction in which to show more content.
    #[arg(value_parser = DIRECTIONS)]
    pub(crate) direction: String,
    /// The element to scroll: an `@ref` or text. The default is the largest scrollable element.
    #[arg(long, alias = "in")]
    pub(crate) within: Option<String>,
    /// Continue to scroll until this text or an `@ref` is on screen. Use `A|B` to accept either text.
    #[arg(long)]
    pub(crate) until: Option<String>,
    /// Stop after this many scrolls. The default is 30.
    #[arg(long)]
    pub(crate) max: Option<u32>,
    /// Continue to scroll and print each row of the list, up to this many rows. The default is 100 when the
    /// flag has no value.
    #[arg(long, num_args = 0..=1, default_missing_value = "100", conflicts_with = "until")]
    pub(crate) collect: Option<u32>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct FindVerb {
    /// The text to find. Use `A|B` to accept either text.
    pub(crate) text: String,
    /// Match only elements with this role, such as `button` or `cell`.
    #[arg(long)]
    pub(crate) role: Option<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct TypeVerb {
    /// The text to type. Leave it out with `--secret`.
    pub(crate) text: Option<String>,
    /// Tap this field first. Give an `@ref`, a point `x,y` or the field text.
    #[arg(long)]
    pub(crate) into: Option<String>,
    /// How to enter the text: `paste` for speed, `set` to replace the field value, or `keys` for one
    /// key at a time.
    #[arg(long, value_parser = ["paste", "set", "keys"])]
    pub(crate) mode: Option<String>,
    /// Press Enter after the text.
    #[arg(long)]
    pub(crate) submit: bool,
    /// With `--into`, add to the field text instead of replacing it.
    #[arg(long)]
    pub(crate) append: bool,
    /// Read the text from stdin or `PHONEDRIVER_SECRET`. Keep it out of logs and traces.
    #[arg(long)]
    pub(crate) secret: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ClearVerb {
    /// The field to clear: an `@ref`, a point `x,y` or the field text.
    pub(crate) target: String,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ShellVerb {
    /// The command to run, such as `cmd uimode night yes`. Leave it out with `--secret`.
    pub(crate) command: Option<String>,
    /// Keep only output lines that contain one of these words. Separate words with `|`. Ignore case.
    #[arg(long)]
    pub(crate) grep: Option<String>,
    /// Keep this many lines of output. The default is 40. A value of 0 keeps all lines.
    #[arg(long)]
    pub(crate) head: Option<usize>,
    /// Stop the command after this many seconds. The default is 30. The maximum is 600.
    #[arg(long)]
    pub(crate) time_limit: Option<u64>,
    /// Read the command from stdin or `PHONEDRIVER_SECRET`. Keep it out of logs and traces.
    #[arg(long)]
    pub(crate) secret: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct SaveVerb {
    /// Where to write the steps. Write one JSON object on each line.
    pub(crate) file: PathBuf,
    /// Save the steps of two or more devices as one scene in the order that they were done. Each step
    /// names the person who did it. Use `--as alice=emulator-5554 --as bob=emulator-5558`. This option
    /// is experimental.
    #[arg(long = "as", value_name = "NAME=DEVICE", value_parser = crate::scene::parse_person)]
    pub(crate) people: Vec<(String, String)>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct ReplayVerb {
    /// The steps file.
    pub(crate) file: PathBuf,
    /// Start at this step, where step 1 is the first. Do the previous step yourself first.
    #[arg(long, default_value_t = 1)]
    pub(crate) from: usize,
    /// Compare the screen after each step with the screenshot in this folder for that step. Stop at the
    /// first step whose text changed. A step with no screenshot keeps its own screen. The command
    /// ignores the status bar and a Simulator home indicator.
    #[arg(long, value_name = "DIR")]
    pub(crate) screens: Option<PathBuf>,
    /// Set a value for `{{name}}` in the file text, such as `--var user=ada`. Repeat it for more
    /// values. `{{run}}` is a short id that is new in each replay. A variable is not a secret. A secret
    /// comes from the environment variable that the file names, such as `PHONEDRIVER_SECRET_1`.
    #[arg(long = "var", value_name = "NAME=VALUE", value_parser = parse_var)]
    pub(crate) vars: Vec<(String, String)>,
    /// Run on a build of the app that differs from the build where the file was saved. Without this
    /// option, the replay refuses another build.
    #[arg(long)]
    pub(crate) any_build: bool,
    /// Stop after this step.
    #[arg(skip)]
    pub(crate) until: Option<usize>,
    /// Continue after a failed assertion and report all failed assertions. Without this option, the
    /// replay stops at the first failure. The exit code is 6.
    #[arg(long)]
    pub(crate) keep_going: bool,
    /// When the named control is gone, find it by its position between its neighbors and report what it
    /// found. The command refuses controls of another kind, controls that spend or delete, and choices
    /// between two controls.
    #[arg(long)]
    pub(crate) heal: bool,
    /// With `--heal`, write the healed steps back to the file after every step passes.
    #[arg(long, requires = "heal")]
    pub(crate) write: bool,
    /// The device for each person named in the scene steps, such as `--as alice=emulator-5554`. Repeat
    /// it for each person. This option is experimental.
    #[arg(long = "as", value_name = "NAME=DEVICE", value_parser = crate::scene::parse_person)]
    pub(crate) people: Vec<(String, String)>,
    /// Give a person in the scene a separate Android user for this run with these apps. Use the lane
    /// from `--as`, such as `--profile bob=com.example.chat`. The command removes the user when the run
    /// ends. This option is experimental.
    #[arg(long = "profile", value_name = "NAME=PACKAGE[,PACKAGE]", value_parser = crate::profile::parse)]
    pub(crate) profiles: Vec<(String, Vec<String>)>,
    /// Use the environment that this file holds for the run instead of the `.env` file beside the
    /// steps. The command sends an `env` request and restores the environment after the run.
    #[arg(long, value_name = "FILE")]
    pub(crate) env: Option<PathBuf>,
    /// Do not change the `.env` file beside the steps. Run on the device as it is.
    #[arg(long)]
    pub(crate) no_env: bool,
    /// Shake the run on an Android emulator or an iOS Simulator. Between steps, the run applies one
    /// interruption. It can rotate the device, send the app to the background and back, or kill the
    /// app process in the background and restore it. It can also send a low-memory signal, send a
    /// notification, or remove the network for 3 seconds. The seed chooses the interruption. Use `--chaos 7`, or
    /// `--chaos 7:50` to interrupt half of the gaps. The default is 30 percent. A Simulator has no
    /// low-memory signal and no network of its own. The run skips those two there, and the reply says
    /// so. The same seed applies the same interruptions. The reply names each interruption and the step
    /// that broke. The run never interrupts a step that spends money or deletes data before that step.
    #[arg(long, value_name = "SEED[:PERCENT]")]
    pub(crate) chaos: Option<String>,
    /// Run once for each test persona and report each result, such as `edge-unicode,rtl-arabic`. A
    /// persona fills a fixed set of blank values: `{{name}}`, `{{first}}`, `{{last}}`, `{{email}}`,
    /// `{{phone}}` and `{{username}}`. It also fills `{{birthday}}`, `{{address}}`, `{{city}}`,
    /// `{{zip}}`, `{{company}}` and `{{bio}}`. The personas are `edge-unicode`, `rtl-arabic`,
    /// `long-names`, `leap-day` and `invalid-email`. A `--var` value takes priority over a persona
    /// value.
    #[arg(long, value_name = "PERSONA", value_delimiter = ',')]
    pub(crate) persona: Vec<String>,
    /// A condition to hold after every step, such as `--invariant no-text:Error`. Repeat the option to
    /// add more conditions. A condition is `text:TEXT`, `no-text:TEXT`, `screen:TEXT`, `audit`,
    /// `net-clean`, `perf:LIMIT[,LIMIT]` or `storage:CHECK[,CHECK]`. The `perf` condition uses each
    /// step's frame count from before the step, as `assert perf` does. The `storage` condition compares
    /// against the session baseline, or against a baseline taken before the first step. The replay
    /// stops at the first condition that does not hold and names the step.
    #[arg(long = "invariant", value_name = "SPEC", value_parser = crate::assertion::invariant)]
    pub(crate) invariants: Vec<crate::assertion::Invariant>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct TeachVerb {
    /// The steps file. `internet` saves `internet.steps`. `paths/<app id>/<name>.steps` saves a path of
    /// that app.
    #[arg(required_unless_present = "stop")]
    pub(crate) file: Option<PathBuf>,
    /// Before the teaching starts, open this app on its first screen. The flow then starts there and replays from
    /// any screen.
    #[arg(long)]
    pub(crate) app: Option<String>,
    /// End the teaching on the device. The shell that started the teaching saves the steps.
    #[arg(long, conflicts_with_all = ["file", "app"])]
    pub(crate) stop: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct RecordVerb {
    /// The action: `start` or `stop`.
    #[arg(value_parser = ["start", "stop"])]
    pub(crate) action: String,
    /// With `start`, write the video to this path on the daemon's machine instead of the `tmp` folder.
    #[arg(short, long)]
    pub(crate) output: Option<PathBuf>,
    /// With `start`, record the video at this constant frame rate from 1 to 60. Above 30, the command
    /// also requests that rate from an Android device stream.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=60))]
    pub(crate) fps: Option<u32>,
    /// With `start`, draw a ripple where each tap goes in a 60 fps copy. `--fps` changes that rate.
    #[arg(long)]
    pub(crate) ripples: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct SettingVerb {
    /// The action: `find`, `get`, `set`, `open` or `restore`.
    #[arg(value_parser = ["find", "get", "set", "open", "restore"])]
    pub(crate) action: String,
    /// The search words, the key, each key and its new value, the settings screen key, or the keys to
    /// restore.
    #[arg(required_if_eq_any = [("action", "find"), ("action", "get"), ("action", "set"), ("action", "open")])]
    pub(crate) args: Vec<String>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct PressVerb {
    /// The key or button to press.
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
    /// The page to write, or a folder to write it in. The default is `bug-<date>-<time>.html` in the
    /// current folder with UTC time. The steps file goes beside the page.
    #[arg(short, long)]
    pub(crate) output: Option<PathBuf>,
    /// Print the report as Markdown with the steps in it. Write no file.
    #[arg(long, conflicts_with_all = ["html", "text"])]
    pub(crate) md: bool,
    /// Write the page. `bug` writes the page without this option too.
    #[arg(long, conflicts_with = "text")]
    pub(crate) html: bool,
    /// Print only the text for an issue and write no page. The command writes the steps file that it
    /// names and prints its path on stderr.
    #[arg(long)]
    pub(crate) text: bool,
    /// Keep only the last N steps in the steps file.
    #[arg(long, value_name = "N", value_parser = at_least_one)]
    pub(crate) last: Option<usize>,
    /// Also write the kept video to PATH. The video covers about the last 30 seconds of the screen. Use
    /// `.mp4`, or `.h264` for the raw stream.
    #[arg(long, value_name = "PATH", conflicts_with = "md")]
    pub(crate) video: Option<PathBuf>,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct DaemonVerb {
    #[command(subcommand)]
    pub(crate) command: Option<DaemonCommand>,
    /// Run detached from the terminal. The CLI starts the daemon this way when none is running.
    #[arg(long)]
    pub(crate) detach: bool,
    /// Keep observation text and text targets in the trace files.
    #[arg(long, env = "PHONEDRIVER_TRACE_FULL", value_parser = BoolishValueParser::new())]
    pub(crate) trace_full: bool,
    /// Keep a copy of every screenshot beside the trace file.
    #[arg(long, env = "PHONEDRIVER_TRACE_SCREENS", value_parser = BoolishValueParser::new())]
    pub(crate) trace_screens: bool,
    /// Keep before and after pictures of changed actions beside the trace files.
    #[arg(long, env = "PHONEDRIVER_TRACE_PICTURES", value_parser = BoolishValueParser::new(), default_value_t = true, num_args = 0..=1, default_missing_value = "true")]
    pub(crate) trace_pictures: bool,
    /// Use the host side of the farm over stdin and stdout. This runs the daemon protocol for `ssh host
    /// phonedriver daemon --stdio`.
    #[arg(long, conflicts_with = "detach")]
    pub(crate) stdio: bool,
    /// With `--stdio`, set `NAME=VALUE` for the daemon that it starts. `config.toml` names these
    /// values.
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
    /// Also probe physical phones and tablets, which the command only lists by default. A device held
    /// by another live session is still not probed unless `--device` names it.
    #[arg(long)]
    pub(crate) all_devices: bool,
    /// Download Google's Android Platform-Tools for adb when no adb is installed. If you run this
    /// option, you accept Google's Android SDK License Agreement for the person. An agent must ask the
    /// person first.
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
    /// Print what the command would do and change nothing.
    #[arg(long)]
    pub(crate) dry_run: bool,
    /// Stop after the agents. Do not run the doctor checks.
    #[arg(long)]
    pub(crate) register_only: bool,
    /// Also write the skill, which `phonedriver skill` prints, where each found agent reads a person's
    /// skills.
    #[arg(long)]
    pub(crate) skill: bool,
    /// Remove what `init` and `start` added to each agent: the server entry, and the skill if its text
    /// is from this version. The command leaves and names anything else.
    #[arg(long, conflicts_with_all = ["skill", "register_only"])]
    pub(crate) remove: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct StartVerb {
    /// Answer yes to questions that are safe to answer for the person. See docs/reference.md. The
    /// command never answers yes to a download.
    #[arg(long)]
    pub(crate) yes: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct McpVerb {
    /// Ask the daemon for a durable evidence receipt for each `act`, returned as `structuredContent`.
    #[arg(long)]
    pub(crate) evidence: bool,
}

#[derive(Args, Clone)]
#[group(skip)]
pub(crate) struct LiveVerb {
    /// The port to listen on at 127.0.0.1. By default, the system picks a port.
    #[arg(long, default_value_t = 0)]
    pub(crate) port: u16,
    /// Let a click on a desktop notification open this page. The command keeps its address and key in
    /// an owner-only file under the phonedriver home while it runs.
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
