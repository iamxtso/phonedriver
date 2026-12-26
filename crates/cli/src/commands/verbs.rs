use super::*;

pub(super) const DIRECTIONS: [&str; 4] = ["up", "down", "left", "right"];

/// The verbs 0.1.8 shipped that 0.2.0 folded into others (decision D1111), and the words that run them now. The other
/// verbs D1111 folded never shipped in a release, so no script names them.
const FOLDED: &[(&str, &[&str])] = &[
    ("pair", &["wifi", "pair"]),
    ("untether", &["wifi", "untether"]),
];

/// A command line whose verb is a folded one, as the verb that does it now, with a note on stderr, so a 0.1 script
/// keeps working while `--help` lists only the new verb (decision D1168). Only the top-level verb is read, after the
/// global options and their values; any other command line is returned as it is.
pub fn forwarded(args: impl IntoIterator<Item = std::ffi::OsString>) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = args.into_iter().collect();
    let cli = command();
    let valued: Vec<String> = cli
        .get_arguments()
        .filter(|a| a.get_action().takes_values())
        .filter_map(|a| a.get_long())
        .map(|l| format!("--{l}"))
        .collect();
    let mut at = 1;
    while let Some(a) = args.get(at).and_then(|a| a.to_str()) {
        if valued.iter().any(|v| v == a) {
            at += 2;
        } else if a.starts_with("--") {
            at += 1;
        } else {
            break;
        }
    }
    let word = |i: usize| args.get(i).and_then(|a| a.to_str()).map(str::to_string);
    let Some(verb) = word(at) else {
        return args;
    };
    if verb == "ios"
        && word(at + 1).as_deref() == Some("wifi")
        && cli
            .find_subcommand("ios")
            .is_some_and(|ios| ios.find_subcommand("wifi").is_none())
    {
        args.remove(at);
        eprintln!("note: `phonedriver ios wifi` is now `phonedriver wifi`");
        return args;
    }
    if cli.find_subcommand(&verb).is_some() {
        return args;
    }
    let Some((_, now)) = FOLDED.iter().find(|(old, _)| *old == verb) else {
        return args;
    };
    eprintln!(
        "note: `phonedriver {verb}` is now `phonedriver {}`",
        now.join(" ")
    );
    args.splice(at..=at, now.iter().map(|w| std::ffi::OsString::from(*w)));
    args
}

#[derive(Subcommand, Clone)]
pub(crate) enum Verb {
    /// List devices, tier, capabilities and leases. `(default)` marks the one `start` saved, which a command that
    /// names no device takes when several are connected.
    Devices,
    /// Save a moment under a name (`checkpoint <name>` or `checkpoint save <name>`), put one back (`checkpoint rewind
    /// <name>`), or list (`checkpoint list`) or delete (`checkpoint rm <name>`) the saved ones.
    /// `phonedriver checkpoint signed-in --app Shop` saves that app's data: the app is stopped while its data is
    /// copied, then started again. Without `--app`, an Android emulator saves its whole state (disk, memory and
    /// running apps), and any other device the data of the app in front. A rewind replaces an app's data and starts
    /// the app on its first screen, or an emulator's whole state, and the screen is the saved one: what is there now
    /// is gone. On a phone only an app phonedriver installed is touched.
    Checkpoint(CheckpointVerb),
    /// Return the layout tree of the screen as JSON in the Android CLI's shape.
    Layout(LayoutVerb),
    /// Capture the screen or resolve `#N` labels in an annotated capture.
    Screen(ScreenVerb),
    /// Tap `@ref`, `#id`, `x,y` in screen coordinates (Android physical pixels, iOS points), or the element with this text.
    Tap(TapVerb),
    /// Press at `from`, hold, drag to `to` and lift: reorder a list, move an item, drag a handle. Targets are `@ref`, `x,y` or text.
    Drag(DragVerb),
    /// Two fingers: `out` spreads them to zoom in, `in` closes them to zoom out. At the screen's center, or at `--at`.
    Pinch(PinchVerb),
    /// Open an app by name or package and show its first screen.
    Launch(LaunchVerb),
    /// Open a web link or deep link in the app that handles it.
    Open(OpenVerb),
    /// List the apps that can be launched, or `install <path>`, `stop`, `clear` (data) or `uninstall` one by name or id,
    /// or `grant` or `revoke` its permissions: `phonedriver apps revoke Maps location`, or `notify` it: send it a push
    /// notification to test how it handles one (the iOS Simulator only):
    /// `phonedriver apps notify Mail '{"aps":{"alert":"Hi"}}'` or `--file payload.json`.
    Apps(AppsVerb),
    /// Drag from the middle of the screen, or of `--from`, the way a finger does.
    Swipe(SwipeVerb),
    /// Scroll the content so more of it shows in `direction`, or until `--until` text shows.
    Scroll(ScrollVerb),
    /// List the elements whose text contains this text, in any case.
    Find(FindVerb),
    /// Type text into a field. With `--into` the text replaces what the field holds. Secrets come from stdin or PHONEDRIVER_SECRET, never from arguments.
    Type(TypeVerb),
    /// Empty a text field: `@ref`, `x,y` or the field's text.
    Clear(ClearVerb),
    /// Run a command in the device's shell (Android: the agent's shell, no `adb` spawn, or `emu <command>` for an
    /// emulator's console; Simulator: `simctl <subcommand> ...` with the device filled in, and programs only with
    /// PHONEDRIVER_HOST_SHELL=1). Prints the exit code, trimmed output, and what changed on
    /// screen. Secrets come from stdin or PHONEDRIVER_SECRET.
    Shell(ShellVerb),
    /// Save what this session has done so far as a steps file that `replay` runs again with no model. The
    /// session's list of steps starts again empty. Saved as `paths/<app id>/<name>.steps` the run is a path of that
    /// app: it ends by waiting for the screen it arrived on, `launch` names it, and a replay answers with the screen.
    Save(SaveVerb),
    /// Run a steps file from `save`, in order, with no model. It stops at the first step that fails, or that
    /// changes nothing where it changed the screen when saved, prints the screen and says how to go on.
    Replay(ReplayVerb),
    /// Watch a person do a flow on the phone once and save it as a steps file that `replay` runs with no model.
    /// Each touch prints as the step it became, named by what was under the finger; typed text becomes a blank with
    /// what was typed as its example, and a password a secret the replay reads from its environment. Enter here or
    /// `teach --stop` from another shell ends it.
    Teach(TeachVerb),
    /// Record the screen to an MP4 file (Android and the iOS Simulator): `record start`, the actions to show, then `record stop`, which
    /// prints the file and, beside it, a `.steps.jsonl` file of the actions done meanwhile with their times.
    Record(RecordVerb),
    /// A system setting without its screen (Android 17): `setting find dark` lists keys and what each accepts
    /// (`find "dark theme|media volume"` runs several searches), `setting get <key>` reads one,
    /// `setting set <key> <value> [<key> <value>...]` writes and prints the values afterwards,
    /// `setting open <screen key>` shows a settings screen, and `setting restore [<key>...]` writes back what the
    /// keys (all of them without one) were before phonedriver first changed them on this device.
    Setting(SettingVerb),
    /// Press a button or key: home, back, recents, notifications, lock, volume-up, volume-down, enter, hide-keyboard.
    /// `landscape` turns the screen on its side and `portrait` upright (on Android auto-rotate goes off).
    /// On an Android emulator, `fingerprint` touches the fingerprint sensor with the enrolled finger and
    /// `wrong-fingerprint` with another. On an iOS Simulator they show Face ID a face that matches or one that
    /// does not.
    Press(PressVerb),
    /// `press back`.
    #[command(hide = true)]
    Back,
    /// `press home`.
    #[command(hide = true)]
    Home,
    /// Run steps in order and print one diff at the end; stops at the first step that fails. Each step is a
    /// command line in quotes, such as `batch "tap @e3" "type hello --submit" "press enter"`.
    Batch(BatchVerb),
    /// End this session's hold on the device, putting back the settings it changed and finishing any recording.
    Release,

    /// Write a bug report from the device's last calls as one HTML page: the screen's video to scrub, each call with
    /// its reply and where it touched, the screen now with the code line behind each element, the requests that failed
    /// and the steps that replay the run (`phonedriver replay <file>`, from the app's last launch with `--restart`).
    /// The steps file goes beside the page. Nothing is sent anywhere.
    Bug(BugVerb),
    /// Run the daemon in the foreground or detached; `daemon stop` ends the running one.
    Daemon(DaemonVerb),
    /// The hosts of phonedriver.toml, whose devices work like local ones (`--device host/android:emulator-5554`):
    /// `farm up` connects, `farm down` closes the links, `farm status` shows each host.
    Farm(FarmVerb),
    /// Check adb, Android devices and their agent, Xcode, booted simulators and their runners, attached iPhones, and the daemon socket; each line says ok, warn or fail, with a fix. Emulators and Simulators that no live session holds are probed; a physical phone or tablet, or a device another session holds, is listed and left alone. With `--device`, only that device is probed.
    Doctor(DoctorVerb),
    /// Reach a phone without its cable: `wifi pair` and `wifi untether` for an Android phone, `wifi on` and `wifi off`
    /// for an iPhone or iPad.
    Wifi(WifiVerb),
    /// Add phonedriver to every agent on this machine, then check the devices.
    ///
    /// Claude Code and Codex are asked with their own `mcp add`; Cursor, VS Code and Gemini CLI get the entry in their JSON file. An agent that already has it is left as it is. Run through `npx phonedriver init` the entry is `npx -y phonedriver mcp`, otherwise this binary.
    Init(InitVerb),
    /// From nothing to a phone that answers, in one command.
    ///
    /// Finds the connected devices; with none, starts the one `boot` lists first (a Simulator on a Mac, an Android virtual device elsewhere). Then the checks of `doctor`, the agents of `init`, and one snapshot. Anything that downloads, pairs, signs or changes a setting is asked first, with a default of no; without a terminal nothing is asked and `start` stops at the first question, naming the command that answers it.
    Start(StartVerb),
    /// Serve one page on this machine only, where you watch every phone as an agent drives it.
    ///
    /// Prints an address with a key in it; open that address in a browser on this machine. Nothing else on this machine or the network can use the page.
    Live(LiveVerb),
    /// Serve the tools over MCP on stdio.
    Mcp,
    /// Print SKILL.md, the instructions an agent reads before it uses phonedriver.
    Skill,
    /// Prepare a physical iOS device: `setup` checks the signing team, pairing, Developer Mode and the developer disk image; `register` adds a new device to the team. `phonedriver wifi on` drops the cable.
    Ios(IosVerb),
    /// Print the version.
    Version,
    /// Print what the actions of this session cost the app in front: frames drawn, janky frames, the worst frame and
    /// memory, for the actions run under `--expect perf` (Android; on iOS the memory only). A reply names an action only
    /// when it was notable.
    Perf,
}

#[derive(Subcommand, Clone)]
pub(crate) enum DaemonCommand {
    /// Stop the running daemon and the iOS runners it started. Succeeds when none is running.
    Stop,
}

#[derive(Subcommand, Clone)]
pub(crate) enum ScreenCommand {
    /// Capture the screen as a PNG.
    Capture(ScreenCaptureVerb),
    /// Replace `#N` labels in a string with the center coordinates of the matching box in an annotated screenshot.
    Resolve(ScreenResolveVerb),
}

#[derive(Subcommand, Debug, Clone)]
pub enum IosCommand {
    /// Check the signing team and each attached device, and do what needs no one at the device: show the Developer Mode switch, mount the
    /// developer disk image with Xcode's tool (the only step that talks to Apple). Then build, install and start the runner, so the next command answers at once. Prints `ok` for steps already done.
    ///
    /// Without Xcode (Windows, Linux) there is no signing team: phonedriver mounts the image itself from Xcode's files and starts the runner you installed with Sideloadly.
    Setup {
        /// Without Xcode: download the image files once from github.com/doronz88/DeveloperDiskImage at a pinned commit, checked against pinned SHA-256 hashes.
        #[arg(long)]
        download_ddi: bool,
        /// Without Xcode: mount the image from this folder, which holds Xcode's BuildManifest.plist, Image.dmg and Image.dmg.trustcache.
        #[arg(long, value_name = "FOLDER")]
        ddi: Option<std::path::PathBuf>,
    },
    /// Add a device to the Apple developer account of the signing team and build the runner for it.
    ///
    /// Needed once for a device that team has never signed for; the error that asks for it says so. Xcode does the registration. An account holds 100 iPhones a year. With more than one device pass `--device ios:<udid>`.
    Register,
}

#[derive(Subcommand, Clone)]
pub(crate) enum SensorCommand {
    /// Put a picture in front of an Android emulator's camera (an emulator `phonedriver boot` started): `sensor camera
    /// show qr:phonedriver://login/ab12` a QR code, `sensor camera show shot.png` a PNG, `sensor camera show --from <device>` what
    /// another device's screen shows now, and `sensor camera clear` nothing. An app sees it the next time it opens the
    /// camera. A phone, the iOS Simulator and an iPhone have no camera phonedriver can feed.
    Camera {
        /// `show` or `clear`.
        #[arg(value_parser = ["show", "clear"])]
        action: String,
        /// For `show`: a PNG file, or `qr:` and the text to draw as a QR code.
        what: Option<String>,
        /// For `show`: use a screenshot of this device (an id or a name), not a file.
        #[arg(long)]
        from: Option<String>,
    },
    /// Put a device somewhere (an Android emulator or phone, an iOS Simulator): `sensor location 37.7749,-122.4194`;
    /// `sensor location walk route.gpx` or `sensor location walk "37.77,-122.41;37.78,-122.40"` walks the places in order, a place
    /// each second, at `--speed` meters a second (default 5), and ends when the walk does; `sensor location clear` lets the
    /// device find its own place again. An app sees it with the location permission the app already has. The
    /// device stays there until `clear`. An iPhone is not built.
    Location {
        /// `latitude,longitude`; `walk` and then a GPX file or places joined by `;`; or `clear`.
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
        /// For `walk`: meters a second.
        #[arg(long)]
        speed: Option<f64>,
    },
    /// Print the device's networks: which are up and by what (Wi-Fi, cellular, VPN), the default one, the app and
    /// user ids a VPN carries, DNS, and always-on VPN state (Android). `sensor network offline`, `2g`, `3g`, `lte` or
    /// `lossy` puts an Android emulator on that network until `sensor network clear` (or `full`); `lossy` is 128 kbit/s
    /// up, 384 down and a delay that jumps between 300 and 1500 ms, with no packet lost (the console cannot drop
    /// them). The iOS Simulator and a phone are refused: they use the computer's or their own network.
    Network {
        /// `offline`, `2g`, `3g`, `lte` or `lossy` to put an Android emulator on that network, `clear` or `full` to put
        /// it back.
        profile: Option<String>,
    },
}

#[derive(Subcommand, Clone)]
pub(crate) enum FarmCommand {
    /// Connect to every host in phonedriver.toml and keep the links up, so their devices work like local ones: `--device host/android:emulator-5554`.
    Up {
        /// The file to read, instead of the nearest phonedriver.toml.
        #[arg(long, value_name = "FILE")]
        config: Option<PathBuf>,
    },
    /// Close the links `farm up` made. The daemons on the hosts keep running and end on their own when idle.
    Down,
    /// Show each host of the farm: up or down, its version and devices, and why it is down.
    Status,
}

#[derive(Subcommand, Clone)]
pub(crate) enum WifiCommand {
    /// Pair an Android 11+ phone over Wi-Fi with a QR code.
    ///
    /// Shows a QR code. On the phone open Developer options > Wireless debugging > Pair device with QR code and scan it; the phone is paired and connected. Needs adb's mDNS and the phone on the same Wi-Fi; otherwise pair with the code (see docs/reference.md).
    #[cfg(feature = "android")]
    Pair,
    /// Make an Android phone reachable over any network, such as Tailscale.
    ///
    /// Runs `adb tcpip 5555` on the phone (USB or Wi-Fi), lists its addresses by interface and connects to the first that answers. adb then listens on every network the phone joins until it reboots, so use it only on networks you trust or with Tailscale; `adb usb` or a reboot turns it off.
    #[cfg(feature = "android")]
    Untether,
    /// Let an iPhone or iPad answer this computer over Wi-Fi, so the cable can come off.
    ///
    /// Needs the device on the cable once. It sets the switch Finder shows as "Show this iPhone when on Wi-Fi". The device then answers only computers it already trusts, on the networks it joins. With more than one device pass `--device ios:<udid>`.
    On,
    /// Stop an iPhone or iPad answering this computer over Wi-Fi.
    Off,
}

#[derive(Subcommand, Clone)]
pub(crate) enum StoreShotsCommand {
    /// Mark this moment of the session as a store screenshot: `store-shots mark home` leaves a `shot "home"` step in
    /// the run that `save` writes. A plain `replay` passes it by; `store-shots run` takes the picture there.
    Mark {
        /// A name for the picture: letters, digits, `-`, `_` and `.`.
        name: String,
    },
    /// Take the pictures at each moment a `shot` step of the saved run marks: `phonedriver store-shots run
    /// checkout.steps --sizes android-phone,android-tablet-10 --locales en-US,de-DE`. Each size and language pins its
    /// environment (`env`: the size on an Android emulator, the language, and the status bar dressed as `demo on`
    /// does), replays, takes the pictures into `--out` (`store-shots-<name>/<size>/<locale>/<shot>.png`), checks each
    /// file's pixel size against the store's, and writes `manifest.json`. An iPhone or iPad is the size of its model:
    /// name that size with `--sizes`. With `--on`, several devices share the sizes and languages and work at once.
    Run {
        /// The steps file.
        file: PathBuf,
        /// Store sizes: iphone-6.9, iphone-6.7, iphone-6.5, iphone-6.3, ipad-13, android-phone, android-tablet-7,
        /// android-tablet-10.
        #[arg(long, value_delimiter = ',')]
        sizes: Vec<String>,
        /// Locales, such as `en-US,de-DE`.
        #[arg(long, value_delimiter = ',')]
        locales: Vec<String>,
        /// Devices to share the sizes and languages, at once: each takes the next one when it is free. An Apple size
        /// goes to a device whose screen is that size, when one is listed.
        #[arg(long, value_delimiter = ',')]
        on: Vec<String>,
        /// Where the pictures and the manifest go.
        #[arg(long, value_name = "DIR")]
        out: Option<PathBuf>,
        /// A value for `{{name}}` in the file's text.
        #[arg(long = "var", value_name = "NAME=VALUE", value_parser = parse_var)]
        vars: Vec<(String, String)>,
    },
}
