use super::*;

pub(super) const DIRECTIONS: [&str; 4] = ["up", "down", "left", "right"];

#[derive(Subcommand, Clone)]
pub(crate) enum Verb {
    /// List connected devices and their leases
    ///
    /// List each connected device with its tier, capabilities and leases. The entry marked
    /// `(default)` is the device that `start` saved. A command that names no device uses that device
    /// when several devices are connected.
    Devices,
    /// Save or restore the state of an app or a device
    ///
    /// `checkpoint save <name>` saves a named moment. `checkpoint rewind <name>` restores it.
    /// `checkpoint list` lists saved moments and `checkpoint rm <name>` deletes one.
    ///
    /// `phonedriver checkpoint save signed-in --app Shop` stops the app, copies its data and starts
    /// the app again. Without `--app`, an Android emulator saves its whole state: its disk, memory and
    /// active apps. Other devices save the data of the app in front.
    ///
    /// `checkpoint rewind` replaces the app data and starts the app on its first screen. For an
    /// emulator, it restores the whole state. The screen returns to the saved state. Changes made
    /// after the checkpoint are lost. On a phone, phonedriver changes only an app that it installed.
    Checkpoint(CheckpointVerb),
    /// Print the phonedriver root and its paths
    ///
    /// Print the phonedriver root, every subpath (config.toml, daemon.log, store.db, blobs, recordings, cache
    /// and the runtime directory), whether each exists and what deleting it loses. Reads environment variables
    /// only; creates nothing.
    Paths,
    /// Print the screen as compact text with @eN refs
    ///
    /// Print the screen as compact text with `@eN` refs. Use `--diff` to print only what changed since
    /// the last observation. The refs are targets for `tap`, `type` and other action commands.
    Snapshot(SnapshotVerb),
    /// Capture the screen or resolve #N labels
    ///
    /// Capture the screen as a PNG, or resolve `#N` labels in an annotated capture to screen
    /// coordinates. Use `screen capture --annotate` to label elements on the image.
    Screen(ScreenVerb),
    /// Tap an element by ref, point or text
    ///
    /// Tap a target that is an `@ref`, an `#id`, a point such as `x,y`, or the text of an element. On
    /// Android, `x,y` is in physical pixels. On iOS, `x,y` is in points.
    Tap(TapVerb),
    /// Press and drag a target to another point
    ///
    /// Press and hold at `from`, drag to `to`, then release. Use it to reorder a list, move an item or
    /// drag a handle. The target is an `@ref`, a point such as `x,y`, or text.
    Drag(DragVerb),
    /// Use two fingers to zoom in or out
    ///
    /// Zoom with two fingers. `out` spreads the fingers to zoom in. `in` closes the fingers to zoom
    /// out. The gesture starts at the screen center, or at the point given with `--at`.
    Pinch(PinchVerb),
    /// Open an app by name or package
    ///
    /// Open an app by name or package and show its first screen.
    Launch(LaunchVerb),
    /// Open a URL or deep link in its app
    ///
    /// Open a web link or deep link in the app that handles it.
    Open(OpenVerb),
    /// List and manage apps
    ///
    /// Use `apps` to list the apps that you can launch. Use `apps install <path>`, `apps stop`,
    /// `apps clear`, `apps uninstall`, `apps grant` or `apps revoke` to manage an app by name or id.
    ///
    /// Use `apps notify` to send a push notification to the iOS Simulator. Pass the notification JSON
    /// as an argument or with `--file payload.json`.
    Apps(AppsVerb),
    /// Swipe from the screen center or a point
    ///
    /// Drag from the middle of the screen, or from the point given with `--from`.
    Swipe(SwipeVerb),
    /// Scroll the screen or scroll until text appears
    ///
    /// Scroll the content in `direction` to show more of it. Use `--until` to scroll until the given
    /// text appears.
    Scroll(ScrollVerb),
    /// List elements that contain the text
    ///
    /// List the elements whose text contains the given text. The search ignores case.
    Find(FindVerb),
    /// Type text into a text field
    ///
    /// Type text into a text field. With `--into`, the command replaces the text in the field.
    /// Provide secrets through stdin or `PHONEDRIVER_SECRET`, not as an argument.
    Type(TypeVerb),
    /// Clear the text in a field
    ///
    /// Clear a text field. Give an `@ref`, a point such as `x,y`, or the text of the field.
    Clear(ClearVerb),
    /// Run a shell command on the device
    ///
    /// Run a command in the device shell. On Android, the command runs in the agent shell and does
    /// not start `adb`. A command that starts with `emu` goes to the emulator console. On the iOS
    /// Simulator, `simctl <subcommand>` runs with the device id filled in. Other programs run only
    /// when `PHONEDRIVER_HOST_SHELL=1`.
    ///
    /// The command prints the exit code, trimmed output and screen changes. Provide secrets through
    /// stdin or `PHONEDRIVER_SECRET`.
    Shell(ShellVerb),
    /// Save this session's actions as a steps file
    ///
    /// Save the actions that this session did as a steps file. `replay` can run the file again with no
    /// model. The session starts a new step list after the save.
    ///
    /// The command saves the file as `paths/<app id>/<name>.steps`. The run then belongs to that app.
    /// It ends by waiting for the screen that it arrived on. `launch` names the path. A replay answers
    /// with the screen.
    Save(SaveVerb),
    /// Run a saved steps file again
    ///
    /// Run a steps file from `save` in order with no model. The command stops at the first step that
    /// fails. It also stops at a step that changed the screen when saved but changes nothing now. It
    /// then prints the screen and says how to continue.
    Replay(ReplayVerb),
    /// Record a person's actions as steps
    ///
    /// Watch a person do a flow on the phone and save it as a steps file for `replay`. Each touch
    /// becomes a step and takes the name of the element under the finger. Typed text becomes a blank
    /// with the typed text as its example. A password becomes a secret that the replay reads from the
    /// environment. Press Enter in this shell or run `teach --stop` from another shell to end the
    /// recording.
    Teach(TeachVerb),
    /// Record the screen to an MP4 file
    ///
    /// Record the screen to an MP4 file on Android and the iOS Simulator. Run `record start`, do the
    /// actions to show, then run `record stop`. The command prints the video path and writes a
    /// `.steps.jsonl` file beside the video with each action and its time.
    Record(RecordVerb),
    /// Read or change system settings
    ///
    /// Read or change a system setting on Android 17 without its screen.
    ///
    /// `setting find dark` lists keys and accepted values. `setting find "dark theme|media volume"`
    /// runs several searches. `setting get <key>` reads one value. `setting set <key> <value>` writes
    /// one or more values and prints them again.
    ///
    /// `setting open <screen key>` shows a settings screen. `setting restore [<key>...]` writes back
    /// the values that the keys had before phonedriver first changed them on this device. Without
    /// keys, it restores all changed keys.
    Setting(SettingVerb),
    /// Press a key, device button or rotation command
    ///
    /// Press a key or a device button: `home`, `back`, `recents`, `notifications`, `lock`,
    /// `volume-up`, `volume-down`, `enter` or `hide-keyboard`.
    ///
    /// Use `landscape` or `portrait` to turn the screen. On Android, this turns off auto-rotate.
    ///
    /// On an Android emulator, `fingerprint` touches the fingerprint sensor with the enrolled finger.
    /// `wrong-fingerprint` uses another finger. On an iOS Simulator, these actions show Face ID with
    /// a face that matches or with a face that does not match.
    Press(PressVerb),
    /// Run a list of commands in order
    ///
    /// Run steps in order and print one diff at the end. The command stops at the first step that
    /// fails. Quote each step as a command line. For example:
    /// `batch "tap @e3" "type hello --submit" "press enter"`.
    Batch(BatchVerb),
    /// Release this session's hold on the device
    ///
    /// End this session's hold on the device. The command restores the settings that the session
    /// changed and finishes any recording.
    Release,
    /// Write an HTML bug report
    ///
    /// Write a bug report from the last device calls as one HTML page. The page includes the screen
    /// video, each call and its reply, and where each call touched. It also shows the current screen
    /// with the source line for each element, failed requests, and the steps that replay the run.
    ///
    /// Run `phonedriver replay <file>` from the app's last launch with `--restart`. The command saves
    /// the steps file beside the page. Nothing is sent to a server.
    Bug(BugVerb),
    /// Run or stop the local daemon
    ///
    /// Run the daemon in the foreground or detached. `daemon stop` stops the active daemon.
    Daemon(DaemonVerb),
    /// Manage remote phonedriver hosts
    ///
    /// Use the hosts in `config.toml` as local devices with
    /// `--device host/android:emulator-5554`. `farm up` connects to each host. `farm down` closes the
    /// links. `farm status` shows each host.
    Farm(FarmVerb),
    /// Check adb, Xcode, devices and the daemon
    ///
    /// Check adb, Android devices and their agent, Xcode, booted simulators and their runners,
    /// connected iPhones, and the daemon socket. Each line says `ok`, `warn` or `fail` and gives a
    /// fix.
    ///
    /// The command probes emulators and simulators that no live session holds. It lists a physical
    /// phone or tablet, or a device held by another session, and does not probe it. With `--device`,
    /// it probes only that device.
    Doctor(DoctorVerb),
    /// Connect a phone over Wi-Fi
    ///
    /// Connect a phone without a cable. For an Android phone, use `wifi pair` or `wifi untether`.
    /// For an iPhone or iPad, use `wifi on` or `wifi off`.
    Wifi(WifiVerb),
    /// Add phonedriver to agents on this machine
    ///
    /// Add phonedriver to each agent on this machine and check the devices.
    ///
    /// Claude Code and Codex use their own `mcp add` command. Cursor, VS Code and Gemini CLI get an
    /// entry in their JSON file. If an agent already has the entry, the command leaves it unchanged.
    /// When you run it through `npx phonedriver init`, the entry is `npx -y phonedriver mcp`. In other
    /// cases, the entry uses this binary.
    Init(InitVerb),
    /// Set up a device and check that it answers
    ///
    /// Set up a machine and a phone that answers in one command.
    ///
    /// The command finds connected devices. When none are connected, it starts a default Simulator on
    /// a Mac or an Android virtual device on other systems. Then it runs the `doctor` checks, adds
    /// phonedriver to agents as `init` does, and reads the screen once.
    ///
    /// The command asks before it downloads, pairs, signs or changes a setting. The default answer is
    /// no. Without a terminal, it asks nothing. `start` stops at the first question and names the
    /// command that answers it.
    Start(StartVerb),
    /// View phones in a local browser
    ///
    /// Serve one page on this machine only. Use the page to watch each phone while an agent controls
    /// it.
    ///
    /// The command prints an address with a key. Open that address in a browser on this machine. No
    /// other machine or network client can use the page.
    Live(LiveVerb),
    /// Serve phonedriver tools over MCP on stdio
    ///
    /// Serve the phonedriver tools over MCP on stdio.
    Mcp(McpVerb),
    /// Print the agent instructions for phonedriver
    ///
    /// Print `SKILL.md`, the instructions that an agent reads before it uses phonedriver.
    Skill,
    /// Set up a physical iPhone or iPad
    ///
    /// Set up a physical iOS device. `setup` checks the signing team, pairing, Developer Mode and the
    /// developer disk image. `register` adds a device to the team. Run `phonedriver wifi on` to remove
    /// the cable.
    Ios(IosVerb),
    /// Print the phonedriver version
    Version,
    /// Show the frame and memory cost of actions
    ///
    /// Print what the actions in this session cost the app in front: frames drawn, janky frames, the
    /// worst frame and memory. The command reports actions run with `--expect perf`. On Android it
    /// includes frame data. On iOS it includes memory data only. A reply names an action only when it
    /// is notable.
    Perf,
}

#[derive(Subcommand, Clone)]
pub(crate) enum DaemonCommand {
    /// Stop the running daemon and the iOS runners that it started. The command succeeds when no
    /// daemon runs.
    Stop,
}

#[derive(Subcommand, Clone)]
pub(crate) enum ScreenCommand {
    /// Capture the screen as a PNG.
    Capture(ScreenCaptureVerb),
    /// Replace each `#N` label in a string with the screen coordinates of its box in an annotated
    /// screenshot.
    Resolve(ScreenResolveVerb),
}

#[derive(Subcommand, Debug, Clone)]
pub enum IosCommand {
    /// Check the signing team and each connected device. Do the steps that need no action on the
    /// device: show the Developer Mode switch and mount the developer disk image with Xcode's tool.
    /// The disk image mount is the only step that contacts Apple. Then build, install and start the
    /// runner so that the next command answers at once. The command prints `ok` for steps that are
    /// already done.
    ///
    /// Without Xcode on Windows or Linux, there is no signing team. phonedriver mounts the image from
    /// Xcode's files and starts the runner that you installed with Sideloadly.
    Setup {
        /// Without Xcode, download the image files once from
        /// github.com/doronz88/DeveloperDiskImage at a pinned commit. The command checks the files
        /// against pinned SHA-256 hashes.
        #[arg(long)]
        download_ddi: bool,
        /// Without Xcode, mount the image from this folder. The folder holds Xcode's
        /// BuildManifest.plist, Image.dmg and Image.dmg.trustcache.
        #[arg(long, value_name = "FOLDER")]
        ddi: Option<std::path::PathBuf>,
    },
    /// Add a device to the Apple developer account of the signing team and build the runner for it.
    ///
    /// Run this once for a device that the team has never signed. The error that asks for it says so.
    /// Xcode does the registration. An account can hold 100 iPhones a year. With more than one
    /// device, pass `--device ios:<udid>`.
    Register,
}

#[derive(Subcommand, Clone)]
pub(crate) enum FarmCommand {
    /// Connect to every host in config.toml and keep the links up. Remote devices then work
    /// like local devices with `--device host/android:emulator-5554`.
    Up {
        /// Read this file instead of the nearest config.toml.
        #[arg(long, value_name = "FILE")]
        config: Option<PathBuf>,
    },
    /// Close the links that `farm up` made. The daemons on the hosts keep running and stop when they
    /// are idle.
    Down,
    /// Show each host: up or down, its version and devices, and why it is down.
    Status,
}

#[derive(Subcommand, Clone)]
pub(crate) enum WifiCommand {
    /// Pair an Android 11+ phone over Wi-Fi with a QR code.
    ///
    /// Show a QR code. On the phone, open Developer options, then Wireless debugging, then Pair
    /// device with QR code. Scan the code to pair and connect the phone. This needs adb's mDNS and
    /// the phone on the same Wi-Fi network. If the phone cannot use the QR code, pair with the code
    /// as described in docs/reference.md.
    #[cfg(feature = "android")]
    Pair,
    /// Make an Android phone reachable over any network, such as Tailscale.
    ///
    /// Run `adb tcpip 5555` on the phone over USB or Wi-Fi. The command lists the phone's addresses
    /// by interface and connects to the first address that answers. adb then listens on every
    /// network that the phone joins until the phone reboots. Use this only on networks that you
    /// trust or with Tailscale. Run `adb usb` or reboot the phone to turn it off.
    #[cfg(feature = "android")]
    Untether,
    /// Let an iPhone or iPad answer this computer over Wi-Fi, so you can remove the cable.
    ///
    /// Connect the device with a cable once. The command sets the option that Finder shows as
    /// "Show this iPhone when on Wi-Fi". The device then answers only computers that it already
    /// trusts, on the networks that it joins. With more than one device, pass
    /// `--device ios:<udid>`.
    On,
    /// Stop an iPhone or iPad from answering this computer over Wi-Fi.
    Off,
}
