use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::element::Ref;
use crate::geometry::{Point, Rect};
use crate::render::plural;

pub type DeviceId = String;
pub type SessionName = String;
/// A rendered element line, such as `@e9 button "Network & internet"`.
pub type ElementLine = String;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceSummary {
    pub id: DeviceId,
    pub model: String,
    pub os: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub fn name(self) -> &'static str {
        match self {
            Direction::Up => "up",
            Direction::Down => "down",
            Direction::Left => "left",
            Direction::Right => "right",
        }
    }

    pub fn opposite(self) -> Direction {
        match self {
            Direction::Up => Direction::Down,
            Direction::Down => Direction::Up,
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        }
    }
}

/// Why a search by scrolling stopped without finding its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollEnd {
    /// The list moved, then stopped moving: its end.
    Ended,
    /// The list never moved.
    Stuck,
    /// The scroll limit came first.
    Limit,
}

/// `45s`, or minutes rounded to the nearest from one minute on.
pub fn span(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else {
        format!("{}m", (secs + 30) / 60)
    }
}

fn not_as_expected(what: &str, shows: Option<&str>, expected: &str) -> String {
    let expected = crate::render::quote(expected);
    match shows {
        Some(shows) => format!(
            "{what} shows {}. Expected {expected}.",
            crate::render::quote(shows)
        ),
        None => format!("{what} shows no value. Expected {expected}."),
    }
}

fn stale_message(r: Ref, unseen: bool) -> String {
    if unseen {
        format!("@{r} is from an earlier screen or another session")
    } else {
        format!("@{r} is no longer on screen")
    }
}

fn covered(behind_keyboard: bool, by: Option<&str>) -> String {
    match (behind_keyboard, by) {
        (true, _) => "under the keyboard".into(),
        (false, Some(name)) => format!("under the {name}"),
        (false, None) => "off screen".into(),
    }
}

fn not_reached(query: &str, scrolls: u32, end: ScrollEnd, last: Option<&str>) -> String {
    match end {
        ScrollEnd::Ended => {
            let at = last.map_or_else(String::new, |l| format!(" at \"{l}\""));
            format!(
                "the list scrolled {} and ended{at}. \"{query}\" is not in it",
                plural(scrolls.into(), "time")
            )
        }
        ScrollEnd::Stuck => format!(
            "the list did not move after {}. \"{query}\" was not found",
            plural(scrolls.into(), "scroll")
        ),
        ScrollEnd::Limit => format!(
            "the list scrolled {}, and \"{query}\" is still not on screen",
            plural(scrolls.into(), "time")
        ),
    }
}

/// The operations a session can ask a device for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Tree,
    Screenshot,
    Gesture,
    Key,
    Button,
    OpenUrl,
    Text,
    Clipboard,
    Apps,
    Launch,
    Foreground,
    Ocr,
    App,
    Shell,
    Display,
    Setting,
    Logs,
    Record,
    Page,
    Sight,
    Network,
    Notifications,
    Files,
    Teach,
    Demo,
    Sensor,
    Perf,
    Storage,
    Drain,
    Routes,
    Env,
}

impl Op {
    pub fn name(self) -> &'static str {
        match self {
            Op::Tree => "tree",
            Op::Screenshot => "screenshot",
            Op::Gesture => "gesture",
            Op::Key => "key",
            Op::Button => "button",
            Op::OpenUrl => "open_url",
            Op::Text => "text",
            Op::Clipboard => "clipboard",
            Op::Apps => "apps",
            Op::Launch => "launch",
            Op::Foreground => "foreground",
            Op::Ocr => "ocr",
            Op::App => "app",
            Op::Shell => "shell",
            Op::Display => "display",
            Op::Setting => "setting",
            Op::Logs => "logs",
            Op::Record => "record",
            Op::Page => "page",
            Op::Sight => "source",
            Op::Network => "network",
            Op::Notifications => "notifications",
            Op::Files => "files",
            Op::Teach => "teach",
            Op::Demo => "demo",
            Op::Sensor => "sensor",
            Op::Perf => "perf",
            Op::Storage => "storage",
            Op::Drain => "drain",
            Op::Routes => "routes",
            Op::Env => "env",
        }
    }
}

/// Something only a person can do (architecture 4.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UserAction {
    UnlockDevice,
    AcceptUsbDebugging,
    EnableUsbDebugging,
    AllowXiaomiInjection,
    TrustComputer,
    EnableDeveloperMode,
    MountDeveloperImage,
    SetSigningTeam,
    /// This Mac holds an Apple Development certificate that macOS will not sign with; `reason` is the word
    /// `security find-identity` gives, such as `CSSMERR_TP_NOT_TRUSTED`.
    FixSigningCertificate {
        reason: String,
    },
    ChooseSigningTeam {
        teams: Vec<String>,
    },
    RegisterDevice,
    InstallRunner,
    PairForWifi,
    ApproveSystemPrompt {
        text: String,
    },
    EnableUiAutomation,
}

impl UserAction {
    pub fn message(&self) -> String {
        match self {
            UserAction::UnlockDevice => {
                "The device is locked. Unlock it by hand. phonedriver never enters passcodes.".into()
            }
            UserAction::AcceptUsbDebugging => {
                "The device asks whether to allow USB debugging from this computer.".into()
            }
            UserAction::EnableUsbDebugging => "USB debugging is off on the device.".into(),
            UserAction::AllowXiaomiInjection => {
                "This Xiaomi device blocks input from USB debugging until a second setting is on."
                    .into()
            }
            UserAction::TrustComputer => "The device does not trust this computer yet.".into(),
            UserAction::EnableDeveloperMode => "Developer Mode is off on the device.".into(),
            UserAction::MountDeveloperImage => {
                "The Developer Disk Image is not mounted on the device.".into()
            }
            UserAction::SetSigningTeam => {
                "Running on an iPhone or iPad needs an Apple developer team to sign the runner. This Mac has no valid Apple Development certificate, and PHONEDRIVER_TEAM is not set."
                    .into()
            }
            UserAction::FixSigningCertificate { reason } => {
                format!(
                    "macOS will not sign with the Apple Development certificate on this Mac. The reason is {reason}."
                )
            }
            UserAction::ChooseSigningTeam { teams } => {
                format!(
                    "This Mac has Apple Development certificates for several teams: {}. phonedriver does not choose between them.",
                    teams.join(", ")
                )
            }
            UserAction::RegisterDevice => {
                "This iPhone or iPad is not registered with the Apple developer team that signs the runner. The runner cannot be installed on it."
                    .into()
            }
            UserAction::InstallRunner => {
                "The PhonedriverRunner app is not installed on the device. Without Xcode, phonedriver cannot build and sign it, so it starts the copy you install."
                    .into()
            }
            UserAction::PairForWifi => {
                "This computer has no Wi-Fi pairing with the device, or it has a pairing from before phonedriver 0.1.7. An old pairing cannot confirm that the device on the network is the paired one. Without Xcode, phonedriver reaches a device on Wi-Fi through a pairing it makes once over the cable."
                    .into()
            }
            UserAction::ApproveSystemPrompt { text } => {
                format!("The device shows a prompt that only a person may answer: \"{text}\".")
            }
            UserAction::EnableUiAutomation => {
                "The runner started on the device and did not answer. After each restart, iOS asks for the device passcode once in the \"Enable UI Automation\" prompt before XCTest may drive it. phonedriver never enters passcodes.".into()
            }
        }
    }

    pub fn hint(&self) -> String {
        match self {
            UserAction::UnlockDevice => "Unlock the device, then retry the command.",
            UserAction::AcceptUsbDebugging => "Tap Allow on the device's USB debugging prompt.",
            UserAction::EnableUsbDebugging => {
                "Turn on Settings > Developer options > USB debugging on the device."
            }
            UserAction::AllowXiaomiInjection => {
                "Turn on Settings > Developer options > USB debugging (Security settings)."
            }
            UserAction::TrustComputer => "Unlock the device and tap Trust on its prompt.",
            UserAction::EnableDeveloperMode => {
                "Turn on Settings > Privacy & Security > Developer Mode, then restart the device."
            }
            UserAction::MountDeveloperImage => "Run `phonedriver ios setup` to mount the image.",
            UserAction::SetSigningTeam => {
                "Open Xcode > Settings > Accounts, then sign in with your Apple Account. Choose Manage Certificates and add an Apple Development certificate. phonedriver reads the team from the certificate. To name a team yourself, set PHONEDRIVER_TEAM to its ID. The ID is ten letters and digits under Membership details on developer.apple.com/account. Export PHONEDRIVER_TEAM in the shell that starts the daemon. If a daemon is already running, run `phonedriver daemon stop`. Run `phonedriver ios setup` to check these steps."
            }
            UserAction::FixSigningCertificate { reason } if reason == "CSSMERR_TP_NOT_TRUSTED" => {
                "Download \"Worldwide Developer Relations - G3\" from https://www.apple.com/certificateauthority/. Open it to add it to the keychain. macOS cannot follow the certificate back to Apple, most often because that intermediate certificate is missing. Then run `phonedriver ios setup`."
            }
            UserAction::FixSigningCertificate { .. } => {
                "Open Xcode > Settings > Accounts, then choose Manage Certificates and add a new Apple Development certificate. Then run `phonedriver ios setup`."
            }
            UserAction::ChooseSigningTeam { .. } => {
                "Set PHONEDRIVER_TEAM to the team ID that should sign the runner. Export it in the shell that starts the daemon. If a daemon is already running, run `phonedriver daemon stop`."
            }
            UserAction::RegisterDevice => {
                "Run `phonedriver ios register` with the device connected and unlocked. The command adds the device to your Apple developer account. Then retry the command."
            }
            UserAction::InstallRunner => {
                "Run `phonedriver ios setup` to see where PhonedriverRunner.ipa is. Install that file on the device with Sideloadly, signed with your Apple ID. Turn on Developer Mode if the device asks, then retry."
            }
            UserAction::PairForWifi => {
                "Connect the device with the cable and unlock it. Run `phonedriver wifi on`. Then unplug the device and retry."
            }
            UserAction::ApproveSystemPrompt { .. } => {
                "Answer the prompt on the device, then retry."
            }
            UserAction::EnableUiAutomation => {
                "Ask the device owner to enter the passcode in the \"Enable UI Automation\" prompt. Then retry the command. If the prompt is gone, retry and watch the device for it."
            }
        }
        .into()
    }
}

/// A system window over part of the app: whose it is, whether it is a call's, and whether it lies at the top.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Banner {
    pub who: String,
    pub call: bool,
    pub top: bool,
}

/// Every failure an agent can see, each written to be acted on.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize)]
#[serde(tag = "code_name", rename_all = "snake_case")]
pub enum Error {
    #[error("{}", no_device(requested.as_deref(), connected, unasked, off))]
    NoDevice {
        /// The id passed with `--device` or `PHONEDRIVER_DEVICE` that matches no connected device.
        requested: Option<String>,
        connected: Vec<DeviceSummary>,
        /// Why a place the device could be (adb, the simulators) gave no list, so the device may be there.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        unasked: Vec<String>,
        /// With nothing connected, the devices that are off and that `boot` can start.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        off: Vec<DeviceSummary>,
    },
    #[error("{} devices are connected. Pick one.", connected.len())]
    AmbiguousDevice { connected: Vec<DeviceSummary> },
    #[error("device {id} disconnected")]
    DeviceGone { id: DeviceId },
    /// The daemon failed partway through a call on this device; the next call connects it again.
    #[error("phonedriver failed partway through the call on {id}")]
    Crashed { id: DeviceId },
    #[error("{}", not_as_expected(what, shows.as_deref(), expected))]
    NotAsExpected {
        /// What was checked, as the reply names it: `"Total"`, `@e9`.
        what: String,
        shows: Option<String>,
        expected: String,
    },
    #[error("device {id} is driven by another phonedriver daemon. Process {pid} runs on {host}.")]
    DeviceDriven {
        id: DeviceId,
        pid: u32,
        host: String,
    },
    #[error("{}", action.message())]
    NeedsUser { action: UserAction },
    #[error("{}", stale_message(*r#ref, *unseen))]
    StaleRef {
        #[serde(rename = "ref")]
        r#ref: Ref,
        closest: Option<ElementLine>,
        /// This session has not been shown the ref: it comes from another session or an older daemon.
        unseen: bool,
        /// The screen as it is now, against the one the session last saw, when the reply carries it (issue #37):
        /// empty when nothing differs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        screen: Option<Box<str>>,
    },
    #[error("{}", not_found(query, covered.as_deref()))]
    NotFound {
        /// Boxed slices here and in `similar` for the same limit as `looked`.
        query: Box<str>,
        similar: Box<[ElementLine]>,
        /// Ways the screen can still scroll, as `scroll` arguments: `down`, `right --within @e1`.
        #[serde(default)]
        scrolls: Vec<String>,
        /// What a `tap` scrolled, and scrolled back, while it looked for the text: `down 6 times`, `right to the
        /// end` (decision D140). `scrolls` then holds the ways that go further than it looked. A boxed slice, since
        /// with a `Vec` here and `stayed` an `Error` is 128 bytes, where clippy's `result_large_err` begins.
        #[serde(default, skip_serializing_if = "<[String]>::is_empty")]
        looked: Box<[String]>,
        /// The look could not tell how far it had scrolled, so the screen is where it stopped.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        stayed: bool,
        /// Something on the screen scrolls up. A `tap` does not look there, since a drag that reaches the top pulls
        /// to refresh (decision D140); the hint names the `scroll` that does.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        above: bool,
        /// A dialog is in front, so nothing behind it can be tapped until it is answered.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        dialog: bool,
        /// A system window lies over part of the app, so what was looked for may be under it (decision D568). Boxed
        /// for the same limit as `looked`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        covered: Option<Box<Banner>>,
        /// A text field whose typed value is what was looked for, as its line: a text target names an element, not
        /// what is typed in it (decision D943). Never a password field. Boxed for the same limit as `looked`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        held: Option<Box<str>>,
        /// As `StaleRef::screen`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        screen: Option<Box<str>>,
    },
    #[error("unknown key \"{key}\"")]
    UnknownKey { key: String, valid: Vec<String> },
    #[error("no app named \"{query}\"")]
    NoApp {
        query: String,
        /// Installed apps whose name shares a word with the query or is close to it, as `Name (id)`.
        similar: Vec<String>,
        /// Every installed app's name, when none is similar and the device has few.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        installed: Vec<String>,
    },
    #[error("{} elements match \"{query}\"", matches.len())]
    Ambiguous {
        query: String,
        matches: Vec<ElementLine>,
    },
    #[error(
        "{}@{} is {}",
        if *hid_keyboard { "hid the keyboard, but " } else { "" },
        r#ref,
        covered(*behind_keyboard, covered_by.as_deref())
    )]
    OffScreen {
        #[serde(rename = "ref")]
        r#ref: Ref,
        scroll_hint: Direction,
        /// The element is on screen but the keyboard covers it.
        behind_keyboard: bool,
        /// The element is on screen but this one (a floating `Toolbar`) covers its center.
        covered_by: Option<String>,
        /// Where a tap sent as a point reaches it, when no scroll can bring it out of what covers it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tap_at: Option<Point>,
        /// The call hid the keyboard to reach the element before it refused, so the screen has changed
        /// (decision D942).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        hid_keyboard: bool,
    },
    #[error("@{} is disabled", r#ref)]
    Disabled {
        #[serde(rename = "ref")]
        r#ref: Ref,
    },
    #[error("{}", unsupported(op, reason))]
    Unsupported { op: Op, reason: &'static str },
    #[error("the screen was still changing after {waited_ms} ms")]
    NotSettled {
        waited_ms: u32,
        still_changing: Rect,
    },
    #[error("timed out after {waited_ms} ms waiting for {condition}")]
    Timeout { waited_ms: u32, condition: String },
    #[error("no text field has focus and no keyboard is shown, so nothing was typed")]
    NotFocused {
        /// The text fields on screen, as lines.
        fields: Vec<ElementLine>,
    },
    #[error("the point {x},{y} is outside the screen, whose size is {w}x{h}")]
    PointOffScreen { x: f32, y: f32, w: f32, h: f32 },
    #[error("{}", not_reached(query, *scrolls, *end, last.as_deref()))]
    NotReached {
        query: String,
        scrolls: u32,
        end: ScrollEnd,
        /// The label of the last row in the scroll direction, when the list ended.
        last: Option<String>,
    },
    #[error("another UiAutomation client owns the accessibility bridge. The holder is {holder}.")]
    AutomationConflict { holder: String },
    #[error("connection error: {detail}")]
    Transport { detail: String },
    /// The connection to the device dropped during an input that is not sent again, so it may or may not have landed;
    /// `detail` is the whole message (decisions D740, D741).
    #[error("{detail}")]
    Interrupted { detail: String },
    /// The device answered and did not do what was asked; `detail` is the whole message.
    #[error("{detail}")]
    Refused { detail: String },
    /// A `tap` with `select` opened something it could not set, or the picker read back another value. The picker
    /// was not confirmed (decision D122).
    #[error("{detail}")]
    NotPicked {
        detail: String,
        /// Wheels with no button to confirm them show other values than when the picker opened, so the values are
        /// already taken (decision D969).
        #[serde(default)]
        changed: bool,
        /// The screen as it was left.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        screen: Option<String>,
    },
    /// A field of a `set` read back as something other than what was asked, or is not one `set` can put in a state.
    /// The fields before it stay set (decision D147).
    #[error("{detail}")]
    NotSet { detail: String },
    /// An `assert` did not hold (decision D380): `detail` says what the screen showed instead.
    #[error("assert failed: {detail}")]
    AssertFailed {
        detail: String,
        /// Which assertion: `text`, `no-text`, `value`, `screen`, `pixels`, `audit`, `net-clean`, `net-seen`.
        kind: String,
        expected: String,
        actual: String,
        /// How long it waited for the screen to meet it, in milliseconds.
        waited_ms: u64,
    },
}

fn no_device(
    requested: Option<&str>,
    connected: &[DeviceSummary],
    unasked: &[String],
    off: &[DeviceSummary],
) -> String {
    let Some(requested) = requested else {
        return match off {
            [] => "no device is connected".into(),
            off => format!("no device is connected. Can start: {}", can_be_started(off)),
        };
    };
    if !off.is_empty() {
        return format!("device \"{requested}\" is off");
    }
    let unasked: String = unasked
        .iter()
        .map(|why| format!(". Could not ask: {why}"))
        .collect();
    if connected.is_empty() {
        return format!("no device \"{requested}\" is connected{unasked}");
    }
    let list = connected
        .iter()
        .map(|d| format!("{} ({})", d.id, d.model))
        .collect::<Vec<_>>()
        .join(", ");
    let lane = match requested.contains('+') && crate::device::lane_of(requested).1.is_none() {
        true => ". A lane name is 1 to 8 lowercase letters or digits",
        false => "",
    };
    format!("no device \"{requested}\"{lane}. Connected devices: {list}{unasked}")
}

/// The first six devices that are off, as `iPhone 17 (iOS 26.5)`, and how many more there are.
pub fn can_be_started(off: &[DeviceSummary]) -> String {
    let shown = off
        .iter()
        .take(6)
        .map(|d| format!("{} ({})", d.model, d.os))
        .collect::<Vec<_>>()
        .join(", ");
    match off.len().saturating_sub(6) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// `#share` is both an id and a text (decision D244), so a miss names both readings (D259).
fn unsupported(op: &Op, reason: &str) -> String {
    if reason.starts_with("this screen kept the keyboard") {
        return format!("press hide-keyboard did not close the keyboard: {reason}");
    }
    format!("{} is not supported on this device: {reason}", op.name())
}

/// The hint's sentence that sends the reader to read the screen; a reply that shows it says so instead (D1192).
pub const SNAPSHOT_TO_SEE: &str = "Run `phonedriver layout` to see what is on screen.";

fn above_hint(query: &str, above: &bool) -> String {
    match above {
        false => String::new(),
        true => format!(
            " It may be above. Run `phonedriver scroll up --until {}` to look there.",
            crate::render::quote(query)
        ),
    }
}

fn not_found(query: &str, covered: Option<&Banner>) -> String {
    let said = match query
        .strip_prefix('#')
        .filter(|id| !id.is_empty() && !id.contains(char::is_whitespace))
    {
        Some(id) => format!("no element has the id \"{id}\", and no text \"{query}\" is on screen"),
        None => format!("no element matches \"{query}\""),
    };
    let Some(b) = covered else {
        return said;
    };
    let noun = if b.top { "banner" } else { "window" };
    let thing = if b.call {
        "an incoming call's banner".to_string()
    } else if b.who.starts_with("the ") {
        format!("{}'s {noun}", b.who)
    } else {
        format!("a {} {noun}", b.who)
    };
    let place = if b.top {
        "the top of the screen"
    } else {
        "part of the screen"
    };
    format!(
        "{said}. What covers {place} is {thing}. The element may be under it. Wait for it to go or dismiss it."
    )
}

/// Ends a `Refused` detail when some of the asked writes were made before the refusal; the writes follow it.
pub const ALREADY_SET: &str = "; already set: ";

/// Inside a `Refused` from a touch that was aimed at one app and would have landed on another (decision D362).
pub const TOOK_THE_SCREEN: &str = " took the screen (";

/// Inside a `Refused` from a call Android's declaration of an unanswering app ended or kept from running (D682).
pub const STOPPED_ANSWERING: &str = "stopped answering";

/// Starts a `Refused` from `demo off` that ran and left values not as they were (decision D315).
pub const NOT_PUT_BACK: &str = "demo off could not put back: ";
/// How a refusal starts when an install never reached the device's installer.
pub const INSTALL_NOT_BEGUN: &str = "nothing was installed: the install did not begin";
/// How a refusal starts when the connection dropped while the device was installing and nothing shows it landed.
pub const INSTALL_DROPPED: &str = "the connection to the device dropped during the install";

fn ids(devices: &[DeviceSummary]) -> String {
    devices
        .iter()
        .map(|d| d.id.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

impl Error {
    /// JSON-RPC error code (`docs/protocol.md` section 1).
    pub fn rpc_code(&self) -> i32 {
        match self {
            Error::NoDevice { .. } => -32001,
            Error::AmbiguousDevice { .. } => -32002,
            Error::DeviceGone { .. } => -32003,
            Error::DeviceDriven { .. } => -32021,
            Error::NeedsUser { .. } => -32005,
            Error::StaleRef { .. } => -32006,
            Error::NotFound { .. } => -32007,
            Error::Ambiguous { .. } => -32008,
            Error::OffScreen { .. } => -32009,
            Error::Disabled { .. } => -32022,
            Error::Unsupported { .. } => -32011,
            Error::NotSettled { .. } => -32012,
            Error::Timeout { .. } => -32013,
            Error::AutomationConflict { .. } => -32014,
            Error::Transport { .. } => -32015,
            Error::NotReached { .. } => -32016,
            Error::NoApp { .. } => -32017,
            Error::UnknownKey { .. } => -32018,
            Error::NotFocused { .. } => -32023,
            Error::PointOffScreen { .. } => -32024,
            Error::Refused { .. } => -32025,
            Error::Interrupted { .. } => -32033,
            Error::Crashed { .. } => -32026,
            Error::NotAsExpected { .. } => -32027,
            Error::NotPicked { .. } => -32028,
            Error::NotSet { .. } => -32029,
            Error::AssertFailed { .. } => -32032,
        }
    }

    /// The next thing to do, starting with a verb.
    pub fn hint(&self) -> String {
        match self {
            Error::NotFound {
                covered: Some(_), ..
            } => "Run the same command again after it is gone. Use `phonedriver layout` to see what covers the app.".into(),
            Error::NotFound { dialog: true, .. } => format!(
                "Answer the dialog in front first. What is behind it cannot be tapped until then. {}",
                self.hint_of()
            ),
            Error::NotFound {
                held: Some(line),
                similar,
                looked,
                ..
            } => {
                let field = line.split(' ').next().unwrap_or_default();
                let held = format!(
                    "Use the field's ref, for example `type --into {field}`. A text target matches an element label, not the text in the field ({line})."
                );
                if similar.is_empty() && looked.is_empty() {
                    held
                } else {
                    format!("{held} {}", self.hint_of())
                }
            }
            _ => self.hint_of(),
        }
    }

    fn hint_of(&self) -> String {
        match self {
            Error::NoDevice {
                requested: Some(_),
                off,
                ..
            } if !off.is_empty() => {
                "Start the device in Xcode or Android Studio, then run the command again.".into()
            }
            Error::NoDevice { off, .. } if !off.is_empty() => {
                "Start the device in Xcode or Android Studio.".into()
            }
            Error::NoDevice { unasked, .. } if !unasked.is_empty() => {
                "Run `phonedriver doctor` to check the connection. The device may be where phonedriver cannot list it, such as when adb is not running or a tunnel dropped.".into()
            }
            Error::NoDevice {
                requested: Some(_),
                connected,
                ..
            } if !connected.is_empty() => format!(
                "Pass `--device <id>` or set PHONEDRIVER_DEVICE to one of these connected ids: {}.",
                ids(connected)
            ),
            Error::NoDevice { .. } => {
                "Connect a device or start an emulator. `phonedriver doctor` says what is missing, such as adb, USB debugging or a tunnel.".into()
            }
            Error::AmbiguousDevice { connected } => {
                let named: Vec<String> = connected
                    .iter()
                    .map(|d| format!("{} ({})", d.id, d.model))
                    .collect();
                format!("Pass `--device <id>` with one of these devices: {}.", named.join(", "))
            }
            Error::DeviceGone { id } if id.to_string().starts_with("sim:") => "Start the Simulator in Xcode or the Simulator app, then run the command again. A call that was running when it stopped may have acted. Run `phonedriver layout` to see the screen.".into(),
            Error::DeviceGone { .. } => {
                "Reconnect the device, then run `phonedriver devices`. A call that was running when it disconnected may have acted. Run `phonedriver layout` to see the screen.".into()
            }
            Error::NotAsExpected { .. } => "Run `phonedriver layout` to see the current screen. The check failed, so no step after it ran.".into(),
            Error::AssertFailed { .. } => "Run `phonedriver layout` to see the screen now. The assertion failed, nothing was touched, and no step after it ran.".into(),
            Error::NotSet { .. } => "Check the screen below. The fields before this one stay set, and the fields after it were not tried. Run the form again for the rest. A field already set as asked is left alone.".into(),
            Error::NotPicked { changed: true, .. } => "Set these wheels by hand on the screen below. Turn them back to what they showed if you did not want the change.".into(),
            Error::NotPicked { screen: Some(_), .. } => "Set it by hand on the screen below, or close what the tap opened. Nothing was confirmed.".into(),
            Error::NotPicked { .. } => "Run `phonedriver layout`, then set it by hand or cancel it. Nothing was confirmed.".into(),
            Error::Crashed { .. } => "Run `phonedriver layout` before you repeat the call. The call stopped partway and may have acted. The device connects again on the next call. `daemon.log` has the failure.".into(),
            Error::DeviceDriven { pid, host, .. } => format!(
                "Stop that daemon with `kill {pid}` on {host}, or use another device, then retry."
            ),
            Error::NeedsUser { action } => action.hint(),
            Error::StaleRef { unseen: true, .. } => {
                "Run `phonedriver layout` to read the screen, then use its refs. Refs belong to one session.".into()
            }
            Error::StaleRef {
                closest,
                screen: Some(screen),
                ..
            } => {
                let from = if screen.is_empty() {
                    "The screen is as you last saw it. Use a ref from it."
                } else {
                    "Use a ref from the screen below."
                };
                match closest {
                    Some(line) => format!("{from} Closest ref now: {line}."),
                    None => from.to_string(),
                }
            }
            Error::StaleRef { closest, .. } => match closest {
                Some(line) => {
                    format!("Run `phonedriver layout` for fresh refs. Closest ref now: {line}.")
                }
                None => "Run `phonedriver layout` for fresh refs.".into(),
            },
            Error::NotFound {
                query,
                similar,
                scrolls,
                looked,
                stayed,
                above,
                ..
            } if !looked.is_empty() => {
                let next = if !similar.is_empty() {
                    format!(" Use one of these instead: {}.", similar.join(", "))
                } else if !scrolls.is_empty() {
                    let ways: Vec<String> = scrolls
                        .iter()
                        .map(|way| format!("`phonedriver scroll {way} --until {}`", crate::render::quote(query)))
                        .collect();
                    format!(" Run {} to look further.", ways.join(" or "))
                } else {
                    String::new()
                };
                let back = if *stayed {
                    " without finding it. The screen is where that left it."
                } else {
                    " and back without finding it."
                };
                let (off, scrolled): (Vec<&str>, Vec<&str>) = looked
                    .iter()
                    .map(String::as_str)
                    .partition(|l| l.starts_with("not "));
                let mut said = match scrolled.as_slice() {
                    [] => String::new(),
                    s => format!("The screen scrolled {}{back}", s.join(" and ")),
                };
                for o in off {
                    said = format!("{said} Did not drag {}.", &o[4..]);
                }
                format!("{}{next}{}", said.trim_start(), above_hint(query, above))
            }
            Error::NotFound { similar, .. } if !similar.is_empty() => {
                format!("Use one of these instead: {}.", similar.join(", "))
            }
            Error::NotFound {
                query,
                scrolls,
                screen,
                above,
                ..
            } if !scrolls.is_empty() => {
                let ways: Vec<String> = scrolls
                    .iter()
                    .map(|way| format!("`phonedriver scroll {way} --until {}`", crate::render::quote(query)))
                    .collect();
                format!(
                    "Run {} to scroll until it shows. It may be off screen.{}{}",
                    ways.join(" or "),
                    above_hint(query, above),
                    if screen.is_some() {
                        ""
                    } else {
                        " Or run `phonedriver layout` to see what is on screen."
                    }
                )
            }
            Error::NotFound {
                query,
                screen: Some(screen),
                above,
                ..
            } if screen.is_empty() => format!(
                "Check the screen below. It is as you last saw it, and nothing on it matches.{}",
                above_hint(query, above)
            ),
            Error::NotFound {
                screen: Some(_), ..
            } => "Use what the screen below shows.".into(),
            Error::NotFound { query, above, .. } => format!(
                "{SNAPSHOT_TO_SEE}{}",
                above_hint(query, above)
            ),
            Error::UnknownKey { valid, .. } => {
                format!("Use one of these keys: {}.", valid.join(", "))
            }
            Error::NoApp { similar, .. } if !similar.is_empty() => {
                format!("Use one of these installed apps: {}.", similar.join(", "))
            }
            Error::NoApp { installed, .. } if !installed.is_empty() => format!(
                "Use one of the installed apps if one does the job: {}.",
                installed.join(", ")
            ),
            Error::NoApp { .. } => "Use `phonedriver apps` to list the installed apps.".into(),
            Error::NotFocused { fields } if !fields.is_empty() => format!(
                "Pass `--into` with the field to type into: {}.",
                fields.join(", ")
            ),
            Error::NotFocused { .. } => "Tap the field first, or pass `--into` with its text.".into(),
            Error::PointOffScreen { w, h, .. } => format!(
                "Use coordinates from 0,0 to {w},{h}. On Android these are physical pixels. On iOS they are points. You can also use a ref from `phonedriver layout`."
            ),
            Error::Ambiguous { matches, .. } if matches.iter().all(|m| m.starts_with('@')) => {
                format!("Use a ref instead: {}.", matches.join(", "))
            }
            Error::Ambiguous { matches, .. } => {
                format!(
                    "Use text that only one of these matches: {}.",
                    matches.join(", ")
                )
            }
            Error::OffScreen {
                behind_keyboard: true,
                scroll_hint,
                ..
            } => format!(
                "Hide the keyboard with `phonedriver press hide-keyboard`. Then run `phonedriver scroll {}` to bring the element above it.",
                scroll_hint.name()
            ),
            Error::OffScreen {
                tap_at: Some(at), ..
            } => format!(
                "Tap its point instead with `phonedriver tap {},{}`. The strip along the side of the screen runs its whole height, so no scroll moves it out.",
                at.x.round(),
                at.y.round()
            ),
            Error::OffScreen {
                scroll_hint,
                covered_by: Some(name),
                ..
            } => format!(
                "Scroll first with `phonedriver scroll {}` to move the element out from under the {name}. If nothing scrolls, the element stays covered until that goes.",
                scroll_hint.name()
            ),
            Error::Disabled { .. } => "Run `phonedriver layout` to see what the app needs first, such as a required field, a selection or a permission. The app greys this out until then. Tap its `x,y` only if you are sure.".into(),
            Error::OffScreen { scroll_hint, .. } => {
                format!("Scroll first with `phonedriver scroll {}`.", scroll_hint.name())
            }
            Error::Unsupported { op: Op::Text, .. } => {
                "Use `--mode paste` or `--mode keys`.".into()
            }
            Error::Unsupported { op: Op::Key, .. } => {
                "Use `phonedriver press enter` or tap the field's Done button to end editing.".into()
            }
            Error::Unsupported { op: Op::Display, .. } => {
                "Leave out `--display hidden` and unset `PHONEDRIVER_DISPLAY` to work on the phone's own screen.".into()
            }
            Error::Unsupported {
                op: Op::OpenUrl, ..
            } => "Use a link an installed app opens, such as `https:`, or run `phonedriver launch` with an app name.".into(),
            Error::Unsupported { op: Op::Page, .. } => {
                "Run `phonedriver layout` to list a web view's text as the app draws it. Use `phonedriver find` or `scroll --until` to look further down the page.".into()
            }
            Error::Unsupported { op: Op::Ocr, .. } => {
                "Use `phonedriver screen capture` to look at the screen instead.".into()
            }
            Error::Unsupported { op: Op::Record, .. } => {
                "Use `phonedriver screen capture` for a still of the screen, or record on a device that can. `phonedriver devices` lists them.".into()
            }
            Error::Unsupported { op: Op::Demo, .. } => {
                "Use an iOS Simulator or a newer Android to change the status bar. Nothing was changed on this device.".into()
            }
            Error::Unsupported { .. } => {
                "Run `phonedriver doctor` to see what this device supports.".into()
            }
            Error::NotSettled { .. } => {
                "Run `phonedriver layout --no-idle` to see the screen as it is.".into()
            }
            Error::Timeout { condition, .. } if condition.starts_with("a new notification") => {
                "Increase `--timeout`, or list the notifications on the device to see which ones are up.".into()
            }
            Error::Timeout { .. } => {
                "Increase `--timeout`, or run `phonedriver layout` to check the screen.".into()
            }
            Error::NotReached {
                end: ScrollEnd::Ended,
                ..
            } => "Scroll the other way if it may be earlier in the list. Run `phonedriver layout` to see where the list ended.".into(),
            Error::NotReached {
                end: ScrollEnd::Stuck,
                ..
            } => "Use `--within <list ref>` to name the list that should scroll. Or run `phonedriver layout`.".into(),
            Error::NotReached {
                end: ScrollEnd::Limit,
                ..
            } => "Increase `--max` to keep scrolling. Run `phonedriver layout` to see where the list is.".into(),
            Error::AutomationConflict { holder } => {
                format!("Stop {holder}, then retry the command.")
            }
            Error::Transport { .. } => "Run `phonedriver doctor` to check the connection.".into(),
            Error::Refused { detail } if detail.starts_with("an incoming call") && detail.contains(TOOK_THE_SCREEN) => "Ask the person to answer or decline the call on the phone, then run the same command again.".into(),
            Error::Refused { detail } if detail.contains(STOPPED_ANSWERING) => "Run `phonedriver layout` to see what is in front now. If Android shows an \"isn't responding\" dialog, its buttons close the app or wait for it.".into(),
            Error::Refused { detail } if detail.contains(TOOK_THE_SCREEN) => "Run `phonedriver layout` to see what is in front. When the app you want is there again, run the same command.".into(),
            Error::Refused { detail } if detail.starts_with("focus moved to ") => "Run `phonedriver layout` to see what is in front. Run `phonedriver launch` for the app you want, then run the same command.".into(),
            Error::Refused { detail } if detail.starts_with("the screen turned off") || detail.starts_with("the screen locked") => "Wake the screen. A PIN lock needs the person to unlock it. Then run the same command again.".into(),
            Error::Refused { detail } if detail.contains(ALREADY_SET) => "Check what the message names before you run the command again. The writes it lists as already set were made. The rest were not.".into(),
            Error::Refused { detail } if detail.starts_with("the emulator console asks for a token") => "Copy `.emulator_console_auth_token` from the home folder of the account that started the emulator. On Windows the folder is `%USERPROFILE%`. Or run phonedriver with `HOME` set to that folder. Then run the command again.".into(),
            Error::Refused { detail } if detail.starts_with(INSTALL_NOT_BEGUN) => "Fix what the message names. `phonedriver devices` lists the connected devices. Then run the same command again.".into(),
            Error::Refused { detail } if detail.starts_with(INSTALL_DROPPED) => "When `phonedriver devices` lists the device, `phonedriver apps` shows what is there. Running the same command again is safe.".into(),
            Error::Refused { detail } if detail.starts_with(NOT_PUT_BACK) => "Run the status-bar `demo` off request again. What was there before stays written down until each value is back.".into(),
            Error::Refused { detail } if detail.starts_with("no app on this device opens ") => "Use a link an installed app opens, such as `https:`, or run `phonedriver launch` with an app name.".into(),
            Error::Refused { detail } if detail.starts_with("no device named") => "Run `phonedriver devices` to see the connected devices.".into(),
            Error::Refused { detail } if detail.starts_with("no source line for") && detail.contains("this device gives no source lines") => "Nothing was changed, and asking again gives the same answer. A Flutter or React Native debug build and layout views on Android give source lines, but this device does not. `layout` and `tap` still work on this screen.".into(),
            Error::Refused { detail } if detail.starts_with("no source line for") => "Nothing was changed. The message says what the app or project needs. `layout` and `tap` still work on this screen as it is.".into(),
            Error::Refused { .. } => String::new(),
            Error::Interrupted { .. } => {
                "Check with the command the message names, or run `phonedriver layout` when it names none. Send only what did not land, because running the whole call again can repeat what did."
                    .into()
            }
        }
    }

    /// The JSON-RPC `error` object: `{code, message, data: {code_name, hint, ...fields}}`.
    pub fn to_rpc(&self) -> Value {
        let mut data = serde_json::to_value(self).unwrap_or_else(|_| json!({}));
        if let Value::Object(map) = &mut data {
            let hint = self.hint();
            if !hint.is_empty() {
                map.insert("hint".into(), Value::String(hint));
            }
        }
        json!({ "code": self.rpc_code(), "message": self.to_string(), "data": data })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    use crate::element::Ref;
    use crate::geometry::Rect;

    fn summary() -> DeviceSummary {
        DeviceSummary {
            id: "android:emulator-5554".into(),
            model: "Pixel 9".into(),
            os: "Android 17".into(),
        }
    }

    fn all_user_actions() -> Vec<UserAction> {
        vec![
            UserAction::UnlockDevice,
            UserAction::AcceptUsbDebugging,
            UserAction::EnableUsbDebugging,
            UserAction::AllowXiaomiInjection,
            UserAction::TrustComputer,
            UserAction::EnableDeveloperMode,
            UserAction::MountDeveloperImage,
            UserAction::SetSigningTeam,
            UserAction::FixSigningCertificate {
                reason: "CSSMERR_TP_NOT_TRUSTED".into(),
            },
            UserAction::FixSigningCertificate {
                reason: "CSSMERR_TP_CERT_EXPIRED".into(),
            },
            UserAction::ChooseSigningTeam {
                teams: vec!["TEAMONE".into(), "TEAMTWO".into()],
            },
            UserAction::RegisterDevice,
            UserAction::InstallRunner,
            UserAction::PairForWifi,
            UserAction::EnableUiAutomation,
            UserAction::ApproveSystemPrompt {
                text: "Use Face ID?".into(),
            },
        ]
    }

    fn all_errors() -> Vec<Error> {
        let mut v = vec![
            Error::NoDevice {
                requested: None,
                connected: vec![],
                unasked: vec![],
                off: vec![],
            },
            Error::NoDevice {
                requested: Some("sim:BAD".into()),
                connected: vec![summary()],
                unasked: vec![],
                off: vec![],
            },
            Error::AmbiguousDevice {
                connected: vec![
                    summary(),
                    DeviceSummary {
                        id: "ios:00008110".into(),
                        model: "iPhone 14 Plus".into(),
                        os: "iOS 26.5".into(),
                    },
                ],
            },
            Error::DeviceGone {
                id: "android:emulator-5554".into(),
            },
            Error::Crashed {
                id: "android:emulator-5554".into(),
            },
            Error::DeviceDriven {
                id: "android:emulator-5554".into(),
                pid: 4242,
                host: "mac.local".into(),
            },
            Error::StaleRef {
                r#ref: Ref(4),
                closest: Some("@e9 button \"Network & internet\"".into()),
                unseen: false,
                screen: None,
            },
            Error::NotFound {
                query: "Wifi".into(),
                similar: ["@e4 button \"Wi‑Fi\"".into()].into(),
                scrolls: vec![],
                looked: Box::default(),
                stayed: false,
                dialog: false,
                covered: None,
                held: None,
                above: false,
                screen: None,
            },
            Error::Ambiguous {
                query: "Dark theme".into(),
                matches: vec![
                    "@e7 button \"Dark theme\"".into(),
                    "@e8 switch \"Dark theme\" on".into(),
                ],
            },
            Error::OffScreen {
                r#ref: Ref(30),
                scroll_hint: Direction::Down,
                behind_keyboard: false,
                covered_by: None,
                tap_at: None,
                hid_keyboard: false,
            },
            Error::OffScreen {
                r#ref: Ref(32),
                scroll_hint: Direction::Down,
                behind_keyboard: false,
                covered_by: Some("Toolbar".into()),
                tap_at: None,
                hid_keyboard: false,
            },
            Error::OffScreen {
                r#ref: Ref(31),
                scroll_hint: Direction::Down,
                behind_keyboard: true,
                covered_by: None,
                tap_at: None,
                hid_keyboard: false,
            },
            Error::Disabled { r#ref: Ref(5) },
            Error::Unsupported {
                op: Op::Clipboard,
                reason: "the Simulator tier has no pasteboard service",
            },
            Error::NotSettled {
                waited_ms: 5000,
                still_changing: Rect {
                    x: 0.0,
                    y: 100.0,
                    w: 360.0,
                    h: 200.0,
                },
            },
            Error::Timeout {
                waited_ms: 10_000,
                condition: "appears \"Done\"".into(),
            },
            Error::NoApp {
                query: "phonedriver testbed".into(),
                similar: vec!["Testbed (dev.phonedriver.testbed)".into()],
                installed: vec![],
            },
            Error::NoApp {
                query: "Zork".into(),
                similar: vec![],
                installed: vec![],
            },
            Error::NoApp {
                query: "Notes".into(),
                similar: vec![],
                installed: vec!["Reminders".into(), "Safari".into()],
            },
            Error::UnknownKey {
                key: "bogus".into(),
                valid: vec!["home".into(), "back".into()],
            },
            Error::NotFocused {
                fields: vec!["@e40 textbox \"Search Wikipedia\"".into()],
            },
            Error::NotFocused { fields: vec![] },
            Error::PointOffScreen {
                x: 540.0,
                y: 1200.0,
                w: 411.0,
                h: 923.0,
            },
            Error::NotReached {
                query: "Safari".into(),
                scrolls: 3,
                end: ScrollEnd::Ended,
                last: Some("Developer".into()),
            },
            Error::NotReached {
                query: "Row 640".into(),
                scrolls: 2,
                end: ScrollEnd::Stuck,
                last: None,
            },
            Error::NotReached {
                query: "Row 640".into(),
                scrolls: 30,
                end: ScrollEnd::Limit,
                last: None,
            },
            Error::AutomationConflict {
                holder: "io.appium.uiautomator2.server".into(),
            },
            Error::Transport {
                detail: "adb server closed the stream".into(),
            },
            Error::Refused {
                detail: "battery_saver_screen/battery_saver was not set: Preference not enabled"
                    .into(),
            },
            Error::Interrupted {
                detail: "the connection dropped during this tap".into(),
            },
            Error::NotPicked {
                detail: "no calendar with dated days is on screen".into(),
                changed: false,
                screen: None,
            },
            Error::NotSet {
                detail: "\"Dark theme\" still shows off after it was tapped".into(),
            },
            Error::AssertFailed {
                detail: "\"Receipt\" is not on the screen".into(),
                kind: "text".into(),
                expected: "\"Receipt\" on the screen".into(),
                actual: "\"Cart\"".into(),
                waited_ms: 5000,
            },
        ];
        v.extend(
            all_user_actions()
                .into_iter()
                .map(|action| Error::NeedsUser { action }),
        );
        v
    }

    fn code_of(e: &Error) -> (i32, &'static str) {
        match e {
            Error::NoDevice { .. } => (-32001, "no_device"),
            Error::AmbiguousDevice { .. } => (-32002, "ambiguous_device"),
            Error::DeviceGone { .. } => (-32003, "device_gone"),
            Error::DeviceDriven { .. } => (-32021, "device_driven"),
            Error::NeedsUser { .. } => (-32005, "needs_user"),
            Error::StaleRef { .. } => (-32006, "stale_ref"),
            Error::NotFound { .. } => (-32007, "not_found"),
            Error::Ambiguous { .. } => (-32008, "ambiguous"),
            Error::OffScreen { .. } => (-32009, "off_screen"),
            Error::Disabled { .. } => (-32022, "disabled"),
            Error::Unsupported { .. } => (-32011, "unsupported"),
            Error::NotSettled { .. } => (-32012, "not_settled"),
            Error::Timeout { .. } => (-32013, "timeout"),
            Error::AutomationConflict { .. } => (-32014, "automation_conflict"),
            Error::Transport { .. } => (-32015, "transport"),
            Error::NotReached { .. } => (-32016, "not_reached"),
            Error::NoApp { .. } => (-32017, "no_app"),
            Error::UnknownKey { .. } => (-32018, "unknown_key"),
            Error::NotFocused { .. } => (-32023, "not_focused"),
            Error::PointOffScreen { .. } => (-32024, "point_off_screen"),
            Error::Refused { .. } => (-32025, "refused"),
            Error::Interrupted { .. } => (-32033, "interrupted"),
            Error::Crashed { .. } => (-32026, "crashed"),
            Error::NotAsExpected { .. } => (-32027, "not_as_expected"),
            Error::NotPicked { .. } => (-32028, "not_picked"),
            Error::NotSet { .. } => (-32029, "not_set"),
            Error::AssertFailed { .. } => (-32032, "assert_failed"),
        }
    }

    const VERBS: &[&str] = &[
        "Run",
        "Connect",
        "Pass",
        "Reconnect",
        "Wait",
        "Use",
        "Scroll",
        "Increase",
        "Stop",
        "Unlock",
        "Tap",
        "Ask",
        "Turn",
        "Open",
        "Answer",
        "Check",
        "Hide",
        "Set",
        "Download",
        "Start",
        "Wake",
        "Remove",
    ];

    #[test]
    fn every_variant_serializes_with_code_name_message_and_hint() {
        for e in all_errors() {
            let (code, name) = code_of(&e);
            let v = e.to_rpc();
            let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
            assert_eq!(keys, ["code", "data", "message"], "{e:?}");
            assert_eq!(v["code"], json!(code), "{e:?}");
            assert_eq!(e.rpc_code(), code);
            assert_eq!(v["data"]["code_name"], json!(name), "{e:?}");
            let message = v["message"].as_str().unwrap();
            assert!(!message.is_empty(), "{e:?}");
            let Some(hint) = v["data"]["hint"].as_str() else {
                assert!(matches!(e, Error::Refused { .. }), "{e:?} has no hint");
                continue;
            };
            let first = hint.split_whitespace().next().unwrap_or("");
            assert!(
                VERBS.contains(&first),
                "hint of {name} starts with {first:?}: {hint}"
            );
        }
    }
}
