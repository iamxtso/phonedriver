# Reference

Moved out of the README. Commands use the current binary name, `phonedriver`.

## Commands

`phonedriver --help` lists the commands grouped by task, each with a one-line description, then the global options. `phonedriver <command> --help` prints a command's description and options.

| Group | Commands |
|---|---|
| read the screen | `screen` `snapshot` `find` |
| touch, type and press | `tap` `swipe` `scroll` `drag` `pinch` `type` `clear` `press` |
| open and manage apps | `apps` `launch` `open` |
| manage devices and sessions | `devices` `setting` `shell` `checkpoint` `release` |
| save and replay runs | `save` `replay` `teach` `batch` `record` |
| check and diagnose | `doctor` `perf` `bug` |
| set up a machine | `init` `start` `wifi` `ios` |
| run services and hosts | `daemon` `mcp` `live` `farm` |
| help and version | `skill` `version` |

## Install

One line gets you the prebuilt binary. Each artifact has the Android agent inside.

The shortest route is `npx`. The `phonedriver` npm package is a small launcher: on first run it downloads the binary for your platform from GitHub Releases, checks its SHA-256, caches it and runs it. It contacts GitHub only for that download and sends no telemetry.

```sh
npx -y phonedriver init                                   # add it to every agent on this machine, then check the devices
npx -y phonedriver --version                              # try it
claude mcp add phonedriver -- npx -y phonedriver mcp      # or add it to Claude Code by hand
```

### One command: `start`

`phonedriver start` takes a machine from nothing to a phone that answers, or stops at the one thing you must do. It runs the existing commands in order and prints one line each, a mark and the fact: `✓` done, `·` noted, `!` a warning, `✗` a failure with `fix:` under it, `?` a question.

1. The device list. With a device connected, the next step is 4.
2. `doctor`'s checks of adb and Xcode, and its offer to download adb when none is installed (asked only where there is no Xcode: on a Mac only Android needs adb).
3. Starting the first device that can be started: a Simulator on a Mac, an Android virtual device elsewhere. `--device <name>` starts that one. With no devices connected and no name supplied, `start` has been tested on a Mac with a Simulator and on Windows with a cold Android 17 emulator.
4. `init`'s agents: each agent found gets the server, as `init --register-only` does.
5. One snapshot read. When it fails, `doctor`'s checks of that device follow with their fixes.

```console
$ phonedriver start
phonedriver 0.2.0
  ✓ Xcode 27.0
  · no phone connected, starting iPhone 17 (Simulator)… 22 s
  ✓ Claude Code knows phonedriver; restart it (added, for every project)
  ✓ iPhone 17 · iOS 26.5 · SpringBoard · 13 elements · 5.0 s

  try   phonedriver snapshot
        phonedriver tap "Maps"
        phonedriver live
```

With a device connected and every agent already set up, `start` says so in three lines, the last with the time it took.

Anything that downloads, pairs, signs or changes a setting is asked first, `[y/N]`, one question at a time; anything but yes does nothing. Without a terminal (an agent running it) nothing is asked: `start` stops at the first question with exit code 3 and names the command that answers it, for example `phonedriver doctor --install-adb` after the person accepts Google's terms. `--yes` answers only the questions listed as safe below, and none is: it never answers a download, and never a question that changes how a phone is reached or set up. Decision D521. Exit codes are the other commands': 0 ready, 3 a person must act, 4 no device connected or none to start. Decisions D232 and D233.

The questions `start` asks:

| Question | When | `--yes` | Without a terminal |
|---|---|---|---|
| Install adb (Google's Platform-Tools, D146) | no adb and no working Xcode | never | stops, exit 3, names `phonedriver doctor --install-adb` |
| Keep an iPhone on Wi-Fi (`wifi on`, D47) | an iPhone on the cable, the first time `start` sees it | never: not asked either, a `·` line names the command (D521) | a `·` line names the command; `start` goes on |
| Keep an Android phone on Wi-Fi (`wifi pair`) | an Android 11 or later phone on USB, the first time | never: a person scans the QR code | a `·` line names the command; `start` goes on |

The Wi-Fi offer is a convenience, not a step to a phone that answers, so without a terminal it does not stop `start`. A person's answer to it is kept per phone in the `wifi_offers` table of `~/.phonedriver/store.db` and not asked again; deleting the row asks again. `wifi off` takes an iPhone off Wi-Fi.

`start` keeps the id of the device it ended on in the `default_device` table of `~/.phonedriver/store.db`. With several devices connected, a command that names none takes that device when it is one of them; `--device` and `PHONEDRIVER_DEVICE` always win. `devices` marks that device `(default)`, or says that the saved one is not connected. `phonedriver devices --clear-default` forgets it; the next `start` writes it again. Decisions D234, D1013.

`init` looks for five agents and prints one line for each:

```console
$ npx -y phonedriver init
Claude Code  added, for every project
Codex        already there
Cursor       added to /Users/you/.cursor/mcp.json
VS Code      not found
Gemini CLI   not found

Restart your agent so that it loads phonedriver, then ask it: Open Settings and turn on dark mode.
```

The doctor checks follow (`--register-only` leaves them out, `--dry-run` changes nothing). Claude Code and Codex are asked through their own `mcp add` (Claude Code with `--scope user`). Cursor (`~/.cursor/mcp.json`), VS Code (the user profile's `mcp.json`) and Gemini CLI (`~/.gemini/settings.json`) get the entry in their file; the file's other keys are kept, and its keys come back in alphabetical order. A file that is a symlink stays one and the file it names is written, and a file that was there keeps its permissions. A file that cannot be read as text is not touched. A file that is not plain JSON, or that already has another `phonedriver` entry, is not touched: the line says why and prints the entry to paste. A Claude Code whose `claude plugin list --json` has the phonedriver plugin enabled at `user` scope, and a Cursor with the plugin in `~/.cursor/plugins/local/`, are left without the entry, because the plugin carries the server and both would list the tools twice: the line says so and gives the command or entry to add it anyway (D1211). Codex gives the plugin's server and a `codex mcp add` entry the one name `phonedriver`, so it has the server once either way. An agent that has the plugin and the server both is warned with `!` and told the command or edit that removes the server (`claude mcp remove --scope user phonedriver`; the `phonedriver` key under `mcpServers` in `~/.cursor/mcp.json`); nothing is removed for it (D1214). A plugin of `project` or `local` scope does not stop the user-scoped server, and the line says the tools are listed twice in that project. `init --skill` writes no skill for an agent that has the plugin, which bundles it. VS Code and Gemini CLI have no plugin detected, and are given the entry as before. Started through `npx`, the entry is `npx -y phonedriver mcp` (`cmd /c npx ...` on Windows); started as an installed binary, it is `phonedriver mcp`, or the binary's full path when that name is not on `PATH`.

`init --skill` also puts [`SKILL.md`](../SKILL.md) where each agent it found reads a person's own skills: `~/.claude/skills/phonedriver/` for Claude Code, `~/.copilot/skills/phonedriver/` for VS Code, and `~/.agents/skills/phonedriver/` for Codex, Cursor and Gemini CLI, which share that folder. Each line then ends with what became of it:

```console
$ npx -y phonedriver init --skill
Claude Code  added, for every project · skill written to /Users/you/.claude/skills/phonedriver/SKILL.md
Codex        already there · skill written to /Users/you/.agents/skills/phonedriver/SKILL.md
Cursor       added to /Users/you/.cursor/mcp.json · skill already at /Users/you/.agents/skills/phonedriver/SKILL.md
```

A `SKILL.md` that is already there with other text is left as it is, and the line says to delete it first. Plain `init` installs no skill, because the MCP server lists `snapshot`, `screen`, `act` and `devices` with their arguments and descriptions. The skill is for an agent that drives the `phonedriver` command line with no MCP server, which has no other guide, and for anyone who wants it.

The installers below put a permanent `phonedriver` on your `PATH` instead.

```sh
# macOS and Linux
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/hridaya423/phonedriver/releases/latest/download/phonedriver-installer.sh | sh

# Homebrew (macOS and Linux)
brew install hridaya423/tap/phonedriver
```

```powershell
# Windows
powershell -ExecutionPolicy Bypass -c "irm https://github.com/hridaya423/phonedriver/releases/latest/download/phonedriver-installer.ps1 | iex"
```

The shell and PowerShell installers put `phonedriver` in `$CARGO_HOME/bin` (`~/.cargo/bin`) and add it to your `PATH`. The iOS Simulator runner needs no download: its sources are inside the binary, and the first command that needs it builds it on your Mac with Xcode.

To build from source instead, use Rust 1.99 or later.

```sh
cargo build --release
```

The build packs the Android agent, so it needs the Android SDK with build-tools **37.0.0** and platform **android-37.0**, `d8` and JDK 17. The SDK is found from `ANDROID_HOME`, then `ANDROID_SDK_ROOT`, then the standard Android Studio folder (`~/Library/Android/sdk` on macOS, `~/Android/Sdk` on Linux, `%LOCALAPPDATA%\Android\Sdk` on Windows), then `/opt/homebrew/share/android-commandlinetools` on macOS. Override the versions with `ANDROID_BUILD_TOOLS` and `ANDROID_PLATFORM`; when `ANDROID_BUILD_TOOLS` is unset and 37.0.0 is not installed, the build uses the highest installed build-tools and prints a note. If anything is missing the build says exactly what and how to get it. To skip that step, set `PHONEDRIVER_AGENT_JAR` to a built `phonedriver-agent.jar` (`bash android-agent/build.sh` makes one; none is published yet).

**iOS only, no Android toolchain:**

```sh
cargo build --release -p phonedriver --no-default-features
```

That binary has no Android support (`phonedriver doctor` skips the Android checks). Run the tests with the default features. The binary is `target/release/phonedriver`.

```console
$ target/release/phonedriver version
phonedriver 0.2.0
```

To use a binary you built instead of the npm package, register it with your client by its full path: `claude mcp add phonedriver -- "$PWD/target/release/phonedriver" mcp`.

Run `phonedriver doctor`. It checks adb, each Android device, the agent, UiAutomation, the video stream, Xcode, the simulators, and the permissions of the daemon socket. Each line says `ok`, `warn` or `fail`, and a fix follows every line that is not `ok`. Android allows one UiAutomation client, so while phonedriver's agent runs, `adb shell uiautomator dump` and other UiAutomation tools are killed (exit 137); the `uiautomation` line says so, and `phonedriver daemon stop` frees it. Without `--device` it checks the host and lists every device, and it probes (starts the agent or the runner on) only emulators and Simulators that no live session holds; a physical phone or tablet, and any device another live session holds, is listed with one `not probed` line that says why and gives `phonedriver doctor --device <id>`. `--all-devices` probes physical devices too, still skipping devices another live session holds. `--device <id>` probes that device and nothing else, even if a session holds it. Android draws no frame while nothing on the screen changes, so the `video` line is `ok` on a still screen that is on, once the stream has drawn and is current (D978). On each Simulator it probes, the `touch` line checks that a touch arrives: from the home screen it swipes down, which opens Spotlight, then brings back the app that was in front. It presses Home first, so a Simulator with an app in front that `--device` did not name is left alone: the line says `not checked` and gives the command that does the walk (D1247). When nothing opens, the line fails with `touches are not reaching this Simulator` and says to shut the Simulator down and boot it; in a terminal `doctor` offers to do that, `[y/N]` (D246). `--device` takes what every other command takes, a Simulator's name in any case included: a name nothing has is refused with exit code 4, and a Simulator that is off is said to be off. `--json` prints `{"ok", "checks": [{"status", "name", "detail", "fix"}]}` and asks nothing; with `--install-adb` it is refused (D963). `phonedriver init` runs the default form.

With no adb installed (none on the `PATH`, in the SDK `ANDROID_HOME` names or in Android Studio's), `doctor` and `init` in a terminal offer to download Google's Android Platform-Tools 37.0.3 (16.6 MB on macOS) into `~/.phonedriver/cache/platform-tools`, after you accept Google's [Android SDK License Agreement](https://developer.android.com/studio/terms). The file is checked against a pinned SHA-256, and an adb installed elsewhere always wins. An agent has no terminal to ask in: `doctor` then prints `adb  not installed`, and the agent asks you before it runs `phonedriver doctor --install-adb`. Decision D146.

```console
$ phonedriver doctor
ok    adb server       0029 at 127.0.0.1:5037
warn  android devices  none connected
      fix: Connect a phone with USB debugging on, or start an emulator; `adb devices` lists what adb sees.
ok    xcode            Xcode 27.0, Build version 27A266a
warn  simulators       none booted
      fix: `phonedriver start --device <name>` starts one; `phonedriver devices` lists the ones connected.
ok    daemon socket    /Users/you/.phonedriver/run/daemon.sock mode 600 in a directory of mode 700
```

On a machine with a phone attached, the phone's line is `warn  agent android:R5CT123  not probed: a physical device, which doctor leaves alone unless asked`, followed by `fix: Run `phonedriver doctor --device android:R5CT123` to probe it.`

If the Android agent takes more than 10 seconds to start, the error names the device that timed out. If adb disconnects first, phonedriver reports the closed stream or the read error. Run `phonedriver doctor` to check the connection.

The CLI runs the same loop. `phonedriver skill` prints [`SKILL.md`](../SKILL.md), the instructions an agent reads before it uses the tools.

```sh
phonedriver devices
phonedriver snapshot
phonedriver tap "Dark theme"
phonedriver snapshot
```

### Start a simulator or an emulator

With nothing running, `phonedriver start` starts the first device it can: an iOS Simulator on a Mac, or an Android virtual device elsewhere. `phonedriver start --device <name>` starts a named Simulator or AVD instead, with the model name in any case or the id. The SDK starts a named device with `devices({ boot: "<name>" })`.

A Simulator boots without a window (`open -a Simulator` shows it). A Simulator shut down while phonedriver holds it answers the next call `disconnected`, and stays off (decisions D797, D844, D846). An iOS 27 Simulator read in the first seconds after a boot names no app in front until phonedriver restarts its `CoreSimulatorBridge`, which takes about 10 to 20 s. Status bar overrides made before that restart stay on screen though `simctl status_bar list` no longer shows them (decision D850). When nothing is connected, an error names what can be started (`no device is connected; can be started: iPhone 17 (iOS 26.5)`). Decision D77.

phonedriver runs the SDK's `emulator` program (from `ANDROID_HOME`, `ANDROID_SDK_ROOT`, the folder Android Studio installs to, or the `PATH`) and returns when Android says it has booted. The emulator keeps running after phonedriver's daemon stops; `adb -s emulator-5554 emu kill` stops it. A first boot can take minutes, and on a slow or busy machine the first command after it may fail while Android settles; a later boot resumes from the emulator's saved state in seconds. With `ADB_SERVER_SOCKET` set (adb on another machine), no virtual device is started. Decision D79.

### Copy a Simulator or an emulator

The SDK `fork` call (`fork({ n, stop })` in TypeScript and `fork(n=, stop=)` in Python) makes copies of an iOS Simulator that holds an app with its state, so many agents can start from it. `forkList()` lists the copies and `forkRm(ids, { all })` removes them.

Each copy is a device of its own: `devices` lists it, a session leases it, and an app's data in one copy is not the source's or another copy's. A copy carries what is on the source's disk (apps, their data, `UserDefaults`, settings, keychain files) and boots cold, so nothing running comes with it. The source must be shut down, or `stop` shuts it down for the copy and starts it again; both refuse while a session holds it. Copies are named `<source> (fork N)`, kept in their own device set (`~/.phonedriver/cache/sims`) outside Xcode's and `simctl`'s device lists, and recorded in the `forks` table of `~/.phonedriver/store.db`. `forkRm` deletes only those copies and refuses one a session holds. On a quiet Mac mini (iPhone 17; `docs/spikes/ios.md`, F1), `simctl clone` made each copy in 3.3 s and 7.5 MB, four booted together in 19.6 s, and a booted copy took about 1.2 GB of memory; on a busy Mac two copies took 36 to 54 s. `fork` is an SDK and daemon operation, not an MCP tool. Decisions D159 and D191.

An Android emulator's copy is its AVD started again, read-only, on a console port of its own (D1140). The emulator runs `emulator -avd <AVD> -port <port> -read-only -no-snapshot-save`: it reads the AVD's disks and keeps changes in files of its own that go away when it stops, so copies run side by side and none writes the AVD or its snapshots. The emulator starts a second instance of an AVD only when every running one was started `-read-only`: fork an AVD while it is off, or start the source with `PHONEDRIVER_EMULATOR_ARGS=-read-only`. A fork of a source started without it is refused with the emulator's own words (`Another emulator instance is running. Please close it or run all emulators with -read-only flag.`) and what to do. A copy holds what the AVD's disks hold, not what a running source changed since.

Each copy takes the first console port from 5554 that no emulator has, nothing listens on, and no other start of this daemon holds. `PHONEDRIVER_EMULATOR_ARGS` is added to its command line as to a boot's (`-no-window -memory 2048`), and the emulator needs free disk beside the AVD for each copy's own files. A running fork is not its AVD: starting the AVD does not answer a fork, and the AVD stays among those that are off, so another fork of the AVD starts beside the first. A copy that has not booted Android in 300 s is stopped as hung, as is a started AVD. When one copy of several stops or hangs, the copies already started are stopped through their consoles, or killed with the processes they started (QEMU) when the console does not answer; one whose process already ended is left alone, because its port may be another emulator's by then. The `forks` table keeps each copy's boot id: an emulator's id is its port, and one started later on the port of a copy that stopped takes that id, so `forkRm` and `forkList` stop nothing whose boot id differs and forget the record (`forgot android:emulator-5556: the emulator there now is not the fork phonedriver started, so it was left running`). `forkRm` stops a copy through its console (`kill`) and waits until adb no longer lists it. A phone is refused (`is a phone, and a phone cannot be copied`), and so are an emulator whose AVD is not in the AVD folder (`ANDROID_AVD_HOME`, else `.android/avd`), one behind another computer's adb server, and a machine with no `emulator` program; nothing is started then. `stop` does nothing for an emulator.

### Save an app's data and go back to it

```console
$ phonedriver checkpoint save signed-in --app Shop
ok checkpoint "signed-in" · Shop's data, 238 KB · 1.3 s · the app was started again
$ phonedriver checkpoint rewind signed-in
ok rewound Shop's data to "signed-in" (saved 12 minutes ago, 238 KB) · 2.5 s
app dev.example.shop (Shop)
...the screen after the rewind, as launch gives it...
$ phonedriver checkpoint list
$ phonedriver checkpoint rm signed-in
```

`checkpoint save <name> --app Shop` stops the app, copies its data folder (a copy-on-write clone on a Simulator, a `tar` on Android), keeps it under the phonedriver home and starts the app again. Without `--app`, an Android emulator saves its **whole state** (disk, memory, every running app; about 320 MB on an API 31 image, in 2 s), and a Simulator saves the app in front. `checkpoint rewind <name>` replaces the app's data with the saved copy, so what the app holds now is gone, then starts it on its first screen and prints the screen. A checkpoint belongs to the device it was made on. The data is the app's own files, databases and preferences; what the system keeps for the app elsewhere (the Simulator's keychain, a granted permission, an account on the device) is not in it. On a Simulator any app's data is taken; the runs used the testbed. On an Android emulator the app has to be a debug build (`run-as`) or the image has to give root (a Google APIs image does, a Play Store one does not); a release app on a phone cannot be read, and the reply says so. A rewind is refused while another session holds the device. `checkpoint rewind` of a whole-device checkpoint loads the emulator's saved state in about 4 s and prints the saved screen; every ref read before it is stale. The emulator's own snapshots (`default_boot` and the person's) are never touched: phonedriver's are called `pd-<name>`. Decisions D160, D161.

### iPhone or iPad

A physical iOS device needs the runner signed with your Apple developer team (a free Apple ID is meant to work, not run here, see [#69](https://github.com/hridaya423/phonedriver/issues/69); its signature lasts 7 days, and the next command after that signs the runner again by itself). Plug the device in, unlock it, then:

```sh
phonedriver ios setup                  # signing team, pairing, Developer Mode, developer disk image, then the runner
phonedriver --device ios:<udid> snapshot
```

phonedriver reads the team from this Mac's Apple Development certificate. To make one, sign in under Xcode > Settings > Accounts, choose Manage Certificates and add an Apple Development certificate. With certificates for several teams, set `PHONEDRIVER_TEAM` to the ID of the one to use. The ID is the certificate's organizational unit. It is not the ID in parentheses that `security find-identity` prints after your name.

The runner is signed as `dev.phonedriver.runner.<team ID>`, so each team registers an app ID of its own (a free account can register ten a week, and this one is registered once). To sign it as another ID, set `PHONEDRIVER_BUNDLE_ID`. If macOS holds your certificate and will not sign with it, `phonedriver ios setup` says why: `CSSMERR_TP_NOT_TRUSTED` most often means Apple's "Worldwide Developer Relations - G3" intermediate certificate is missing from the keychain, and [Apple's certificate page](https://www.apple.com/certificateauthority/) has it.

Without a team, the command stops with exit code 3 and says so. If the device has never been used with that team, the command stops with exit code 3 and asks for `phonedriver ios register`, which lets Xcode add the device to the team's Apple developer account (an account holds 100 iPhones a year). With a booted Simulator and an iPhone that has no team, the Simulator is the default device. If you set `PHONEDRIVER_TEAM` or `PHONEDRIVER_BUNDLE_ID`, run `phonedriver daemon stop` afterwards: the daemon reads them when it starts.

#### iPhone without the cable

After the setup above, with the device still on the cable:

```sh
phonedriver wifi on
```

Unplug it. While the device and the Mac are on the same Wi-Fi network, `phonedriver devices` still lists it and most verbs work; `launch` with `--expect net` and, from a Mac, clipboard reads, `perf` and battery reads need the cable. An iPhone over Wi-Fi has not been run on 0.2.0. `phonedriver doctor` says `over Wi-Fi` or `over USB`. The device answers only computers it already trusts. `phonedriver wifi off` stops it.

A session can keep the phone while the cable comes and goes. It stays `ios:<udid>` with the same lease, session, checkpoints and `env` records. When the cable comes out, the call it cut runs again over Wi-Fi if nothing of it reached the phone or running it twice ends the same; otherwise it fails `interrupted` and says where the phone went. phonedriver looks for the phone on the network for up to 10 s. The next reply ends with `moved from usb to wifi`, and `devices` says `ios:<udid> is driven over wifi`. When the cable is back, the phone moves back to it before a later call, at least 30 s after the last move and never during a call, and that reply ends with `moved from wifi to usb`. A call with `--secret` text is carried onto Wi-Fi like any other call; its text stays masked in replies, errors, traces and logs. A phone you did not run `wifi on` for never moves, and nothing is asked of the network about it. The move was proven against fakes of the cable, the network and the phone; no iPhone was unplugged for it. Decisions D826, D1152, D1153.

On a Mac over Wi-Fi, what phonedriver sends to the runner on the phone and what the runner sends back, screens and typed text included (`--secret` text too), crosses the network unencrypted. Only phonedriver can drive the runner, because it must prove the token the runner was started with (decision D106), but anyone who can read the network's traffic can read that stream. Use the cable for secrets, or a network you trust. Off a Mac, the runner's traffic goes through the Wi-Fi pairing's encrypted tunnel, and phonedriver checks that the device on the network is the one it paired with on the cable. A pairing made before 0.1.7 cannot be checked: plug the phone in once and run `phonedriver wifi on` again.

Tested on an iPhone 13 Pro Max (iOS 27.0.1) on one network. An iPhone 14 Plus (iOS 26.1) was found and answered over Wi-Fi; taps on it were not run. A sleeping device stops answering on Wi-Fi until it wakes. phonedriver does not unlock an iPhone. From 0.1.4 it keeps an iPhone awake for 10 minutes after each use and stops on `phonedriver release`; in 0.1.3, set Settings > Display & Brightness > Auto-Lock to Never for a long task. The experimental CoreDevice tier was run on the cable only.  See decision D47.

### Command lines of 0.1

0.2.0 folded duplicate verbs into one each (D1111), and later releases removed more (D1428). The [Commands](#commands) table and `phonedriver --help` list the current commands. Removed top-level verbs, including the folded `pair`, `untether` and `ios wifi` forms, are not forwarded and exit 2 as unknown subcommands.

## Environment variables

| Name | Default | Meaning |
|---|---|---|
| `PHONEDRIVER_HOME` | unset | Overrides the single phonedriver root; must be absolute (empty or a relative value is ignored with a note and the default `~/.phonedriver` is used). The root holds `config.toml`, `daemon.log`, `store.db`, `blobs/`, `recordings/` and `cache/`. Runtime files are outside the root: `$XDG_RUNTIME_DIR/phonedriver` if set, else `$TMPDIR/phonedriver-<uid>` (`/tmp/phonedriver-<uid>` when `TMPDIR` is unset), mode 0700. `phonedriver paths [--json]` prints the root, every subpath with whether it exists and what deleting it loses, the store schema, notes and socket, without creating anything. A root with old or foreign entries is refused, and a newer `store.db` schema is refused naming its version and `PHONEDRIVER_HOME`; there is no migration. No `~/Library` or XDG config/data/state/cache roots are used. On macOS the socket path must stay under about 100 bytes. |
| `PHONEDRIVER_SOCKET` | under the runtime directory | The daemon's socket or named pipe (default `$XDG_RUNTIME_DIR/phonedriver/daemon.sock`, or the runtime fallback). Point it at an `ssh -L` forward to use a remote machine's devices. |
| `PHONEDRIVER_DEVICE` | none | The device to use when `--device` is not given. Also read by `phonedriver mcp`. `<id>+<name>` is a lane of an Android device ([several agents on one phone](#several-agents-on-one-android-phone)). |
| `PHONEDRIVER_DISPLAY` | `main` | `hidden` makes the Android agent work on a second screen the person holding the phone cannot see (Android 13 and later; `--display hidden` does the same). Read by the CLI, `phonedriver mcp` and `doctor`. A call in the other mode reconnects, which takes a few seconds. Tested on an emulator and a HONOR X8 (Android 13); some makers' builds may refuse it. The phone has to be unlocked: on a locked phone the call fails with "The device is locked" and the phone stays asleep. While the agent works, the phone's own screen is kept on, so the phone does not lock under it (D86). |
| `PHONEDRIVER_SESSION` | `default` | The session name, as `--session`. Two agents on one machine each set their own: on `default` they share one lease, one set of refs and one diff baseline, and a command that runs while another process's does is told so once. |
| `PHONEDRIVER_TEAM` | the team of this Mac's Apple Development certificate | Apple developer team ID that signs the iOS runner on a physical device. Needed only with certificates for several teams. |
| `PHONEDRIVER_BUNDLE_ID` | `dev.phonedriver.runner.<team ID>` | The bundle ID the iOS runner is signed as for a physical device, on a Mac. Needed only when your team must use an ID of its own. The app on the device is this ID with `.xctrunner` after it. |
| `PHONEDRIVER_IOS_TIER` | unset | `coredevice` drives an iOS 27 device through its developer services with nothing installed, `runner` through the runner. Unset: the runner, or nothing installed when no runner can be had (no signing team on a Mac, none installed off one; D145). The no-install tier is experimental; when it was chosen this way, a session's first device line ends `nothing installed, the experimental route: \`phonedriver ios setup\` installs the runner` (D261). A screen the phone's accessibility service gave no elements for is read from its picture, and the reply says why in a `hint:` line once per app: the app did not answer, or the service answers for no app, and what brings reads back (D265). |
| `PHONEDRIVER_SIM_HID` | on | `0` sends a Simulator's touches and typing through the iOS runner, as a physical iPhone's go, instead of through the Simulator's own input port (which briefly toggles a hardware keyboard when typing via HID, D1155). A tap then starts the runner. For proving the path an iPhone takes without one (decision D670). |
| `PHONEDRIVER_SIM_RUNNER` | off | `1` starts the iOS runner with every Simulator and reads its tree, presses its buttons, types and takes its screenshots through it, as before 0.2.0. Without it a Simulator is read and typed into through simio (D1155, D1156) and the runner starts when several fingers, a web page, text with quotes, `--` or characters a US keyboard lacks, or a `tap` that looks down a list for its text needs it. Read when the daemon starts. Use it to tell whether a difference on a Simulator comes from simio. |
| `PHONEDRIVER_IOS_CMIO` | off | `1` takes a cabled iPhone's or iPad's screenshots (iOS 17 to 26, on a Mac) through the QuickTime capture macOS offers for it, with nothing installed on the device, instead of through the runner. The app running phonedriver needs the Camera permission. A capture that fails is dropped for the session and the runner takes the screenshots (D1157, D1158). Not yet run against a phone. |
| `PHONEDRIVER_NOTIFY` | on | `off` stops the daemon raising a desktop notification when a phone needs a person (a locked device or a prompt only a person can answer). A click focuses the device's window where it can (D1137): the Simulator on macOS with [`terminal-notifier`](https://github.com/julienXX/terminal-notifier) installed (grant it Notification permission in System Settings if macOS hides its banners), an emulator on Linux with `wmctrl`, and the live page everywhere with `live --notify-link` (command generation is unit-tested; interactive desktop clicks on macOS, Linux and Windows have not yet been verified live). The daemon sends none without a desktop session either (Linux with no `DISPLAY`, `WAYLAND_DISPLAY` or `DBUS_SESSION_BUS_ADDRESS`; Windows in session 0, as an ssh logon or a service is). Read where the daemon starts: run `phonedriver daemon stop` after changing it. |
| `PHONEDRIVER_HOST_SHELL` | off | `1` lets `shell` act on this computer as well as the device: on an iOS Simulator it runs any program (without it only `defaults` and `log show|stream`, with no file named) and the `simctl` forms that read or write a Mac file, on an Android emulator it sends any console command. Read when the daemon starts; see [Shell](#shell) and decision D108. |
| `PHONEDRIVER_EMULATOR_ARGS` | none | Extra flags, separated by spaces, that `start` and the SDK `devices({ boot })` call put after the ones they set when starting an Android emulator (`-no-window -no-audio` on a machine with no display). Read when the daemon starts. See [A camera and a place for the device](#a-camera-and-a-place-for-the-device-emulator-simulator). |
| `PHONEDRIVER_FILES` | none | The one folder on the machine with the device that the SDK `files` call copies from and to (an absolute path). Without it every transfer and every listing is refused. Set it where the daemon starts (for example in the environment given to `connect()`). |
| `PHONEDRIVER_SECRET` | none | The text for `type --secret`, instead of stdin. The daemon shows it as `•••` wherever it later appears on a screen it reads or in a command's output, until the daemon stops; one under four characters (a card security code) only where it is a whole text, such as the value of the field it went into (D1230). A screenshot still shows what the phone shows. |
| `PHONEDRIVER_SIM_SECRET_KEYS` | off | `1` types a Simulator's secrets as keys instead of setting them on their field, for a web page's field or a multi-line view, which cannot be set. Keys go to whatever has the keyboard, so an app that comes to the front meanwhile can receive some of the secret. Read when the daemon connects the Simulator; there is no tool argument for it (D625). |
| `PHONEDRIVER_REPLAY_SECRET_ANY_FIELD` | off | `1` lets `replay` type a secret it reads from `PHONEDRIVER_SECRET_*` into any field. Without it a replayed secret goes only into a password or one-time code field (D105). Read by the process that replays: the CLI or the SDK that runs it. |
| `PHONEDRIVER_TRACE_FULL` | off | `1` keeps observation text and the text of text targets in the traced requests (the daemon reads it at start). Replies are traced as returned either way: a summary or an error can name an element, as in `tapped @e6 "Busy"` or `no element matches "Pay"`. On an iPhone with nothing installed it also writes every message to and from the accessibility service to `daemon.log` as `ax <ms> …` lines, and why the video stream ended (D265): its time and direction, kind, selector, request, attribute, notification and error, elements as process and object numbers, the kind of each answer and its size in bytes, and the bundle id of the app in front. They hold nothing an element shows. On a Simulator it writes one `ax <ms> simio <op> <n> ms` or `ax <ms> runner <op> <n> ms, <w> ms waiting` line per request to simio or the runner, and on an iPhone or iPad driven through the runner the latter, which tells how many reads a call made, through which route, and how long each took (D285). `w` is the part of `n` spent waiting for the request in front of it, often a polled screenshot (D771). |
| `PHONEDRIVER_CRASH_PUSH` | on for an emulator, off for a physical device | `0` turns off, and `1` turns on for a physical device too, Android telling phonedriver of an app's crash or hang as it happens, through the activity controller. A stall there can restart the phone's system; no physical phone has run it. See [Logs and crashes](#logs-and-crashes), D685 and D1145. Read when the daemon starts. |
| `PHONEDRIVER_TREE_AUDIT` | off | Android: `1` has every tree read come with a whole walk of the screen and writes to `daemon.log` whether the answer matched it, without the tree's text (D638). It doubles the work of a read. Read when the daemon starts. |
| `PHONEDRIVER_LAUNCH_TIMING` | off | Android: any value, even `0`, turns it on, and the daemon then writes one line to `daemon.log` per connect to a device, not per call: the connect's own time and its parts, `agent_start`, `deploy` (the jar's push), `hello`, `video` and `first_frame`. A part is timed inside the part it names as `within` (`deploy` in `agent_start`, the rest in `connect`), so two parts of one connect are never added. A part that did not run carries the reason in `skipped` instead of 0 ms, and the line names what it leaves out, `daemon_start`, `device_reach` and `app_draw`, with where each is measured. Written as the connect ends, a failed one too. Read when the daemon first connects, so it holds until the daemon stops. |
| `PHONEDRIVER_TRACE_SCREENS` | off | `1` copies every screenshot next to its trace file. |
| `PHONEDRIVER_TRACE_PICTURES` | on | `1`/`true` keeps before and after PNG pairs as content-addressed blobs under `~/.phonedriver/blobs/sha256/ab/cd/<hash>` and `actions` rows for actions that changed the device (D1438, D1444); `0`/`false` turns it off. Read when the daemon starts. |
| `PHONEDRIVER_AGENT_JAR` | built by `android-agent/build.sh` | Build time only: use this prebuilt Android agent jar. |
| `ADB_SERVER_SOCKET` | `tcp:127.0.0.1:5037` | The adb server to use, for example a tunnel to another machine. |
| `PHONEDRIVER_BASELINE_UPDATE` | off | `1` allows a pixel baseline to be replaced in CI (`CI` set) instead of refusing. |
| `PHONEDRIVER_TEST_DEVICE`, `PHONEDRIVER_TEST_IOS_UDID`, `PHONEDRIVER_BENCH`, `PHONEDRIVER_BIN` | none | Test and benchmark variables; `PHONEDRIVER_BIN` is also the SDK binary override. |

The runner's own `PHONEDRIVER_PORT`, `PHONEDRIVER_BUILD` and `PHONEDRIVER_UDID` are set by phonedriver for the iOS runner and are not for you.

### A device that does not answer

`devices` asks each Android device for its system once per connection, and waits 5 s. One that accepts the command and answers nothing (an emulator on its way out, a wedged USB link) is listed with `not answering` in the OS column and a line under the table, `android:emulator-5562 is not answering: emulator-5562 did not answer `adb shell` within 5 s and is not asked again for 30 s` (`--json` carries the same as `not_answering`). Restart that device, or leave it: calls about other devices do not wait for it.

`--device` takes an id from `devices`, the part after its colon, or the name `devices` prints beside a Simulator, in any case, as device starts and copies do; when two Simulators have the name, the command is refused with their ids (D793). A phone or an emulator is named by id.

A command asks only the devices it is about. `devices --device X` lists every connected id and asks `X` alone, and exits 4 when `X` is not connected (D985); a command that names a device, or a name no device has, asks no other device anything. An AVD's name is asked of the running emulators only when the name you gave is an AVD on this computer, or by `boot`, and is kept for the connection.

### A connection adb drops

adb sometimes drops a device and takes the connection up again: the device reads `offline`, or is not listed, for a moment. A command for a device the daemon has been using waits up to 10 s for it to come back. If the drop ended a call, one that only reads (`snapshot`, `screen capture`, `find`, an SDK `wait`, `check` or `assert`) or a `launch --restart` is then run once more, and a line says so; a call that already sent a touch that may have acted is not (D825). Nothing that may change the device is run again: a cut `record` or a device-setting call fails `interrupted` (D927). A `type` is answered by what its field shows once the device is back: text that landed is not sent again (a `--submit` not yet sent is sent once the field shows the text), a field that still shows what it showed before gets the text once more, and the reply says which. A password or a `--secret` is never typed again: it counts as landed only when a field that was empty shows one dot for each character. A tap or any other action that was in flight is not sent again. Where nothing can be told, the call fails `interrupted` and exit code 4, says the action may or may not have landed, and a replay says which `--from` to run for either case. A device that stays away is waited for once; later commands fail at once.

## A touch that would land elsewhere

A touch is not refused because another app or a call is in front. When a newer screen read during an action sees a call or another app over the front app, the action's summary ends `· an incoming call (System UI) is over the screen` or `· another app (<app>) is over the screen`; `snapshot --json` reports every window with its `package` in the `windows` array. An SDK `wait` that times out after another app or a call took the screen adds `; another app took the screen (<app>)` or `; an incoming call took the screen (System UI)` to the timeout message. When a touch fails with a transport error after it was sent and another app or a call is in front by then, phonedriver answers `another app took the screen (<app>); nothing more was sent` or `an incoming call took the screen (System UI); nothing more was sent` (D362, D517). A call is not answered or declined by phonedriver; answer or decline it on the phone, then run the same command again. A window down one side of the screen with nothing in it (MagicOS's gesture areas) covers nothing. Decisions D362 and D517; proved on an emulator and, for D362, on the Honor X8.

On an iPhone or Simulator, `type --into` and `clear` also look after their tap that the field has focus in the app they were aimed at, and send nothing otherwise: `focus moved to <app>; nothing more was sent` (a notification banner that arrived under the tap opens its app), or `@e4 did not take focus after the tap, so nothing was typed; look at the screen, then type again`. The refusal for another app is proven on Simulators and, with nothing installed, on a physical iPhone (13 Pro Max, iOS 27.0.1). A field that already had focus is typed into or cleared without that tap, after one read that shows it still focused; a field in a web page and an addition are tapped, and wait a second. Android types into such a field without a tap too, web pages included, when it is the only field that reads as focused and in the window on top; for an addition the agent first puts the caret after the last character. A field beside a dialog that lets touches through cannot take keys while the dialog is up: nothing is sent, and the refusal names that window (`input focus is in another window of …`). A window that came up after the call aimed at the field takes the keys. When the tap for the field brought it up with a field of its own focused, as a search screen, a sheet or a popup does, that field is the one typed into: a replace empties it, `--append` adds after what it holds, the reply's `verified` is about it, and plain text stays out of it if it takes a password. On Android a text that did not land is not sent a second time while another field reads as focused. `type` with no `--into` reads the same way right before its keys and sends nothing when another app is in front or no field has focus. On Android the agent itself checks, right before each send of text and of `type`'s own Enter, that the app it is meant for still holds input focus, and sends nothing otherwise (`focus moved to <app>`; `press enter` is not checked, and focus that moves during a long keys text is not seen); a screen of another package in the app's own task, as Settings' search is, counts as the app.

On Android, each send of text or Enter names the app it is meant for, and the agent sends nothing when another app would get the keys: `focus moved to <app>; nothing was sent` (`nothing more` after a tap). A screen of another app inside the same task goes through, as Settings' search does. Proven on an API 37 emulator and an Honor X8 (Android 13). Two limits seen on the Honor X8: for a few seconds after a tap on a field that holds text, a caret handle appears as a small window of the app, which can be mistaken for another window; and where the keyboard lies over a button of a dialog that lets touches through while the dialog holds input focus, the Back that `tap` presses to hide the keyboard closes the dialog, and the reply says the button is no longer on screen. On its side, the Honor X8 still lists its three navigation buttons as the app's, and replies say `another app (gesture) is over the screen`; taps and typing reach the app. Chrome gives a number input's label as its text, so `type` into one answers `NOT verified` although the page took the value; read the page before typing again (API 37 emulator; 0.1.8 does the same).

## A screen that comes back

A reply after an action prints only what changed. When the screen is a new one, but is one you were shown 2 to 8 calls ago, it says so instead of printing it again:

```
ok tapped @e27 "Taps"
screen from 4 calls ago ("Last tap: none") is back, except:
- @e1
+ @e69 text "Last tap: none"
```

The refs of that screen hold again, apart from the lines listed. The closing of a dialog or a step back to the page just left still reads `the screen before the last one is back`. The reply is shortened only when at most a quarter of the new screen's lines differ, in the same app. A `snapshot` read prints the whole screen; a reply after an action compares with the screen before it. A screen read through the daemon `snapshot` method with `interactive`, `within` or `max_lines` is not remembered. Decisions D546, D547.

A list's size is part of what a reply compares: a list that grew or shrank reads `~ @e1 list 12 rows → 13 rows`, whether or not its new rows are on the screen (decision D571).

## Debugging

When something does not work:

- `phonedriver doctor` checks the toolchain, devices and the socket, and says how to fix each problem.
- `~/.phonedriver/daemon.log` holds the daemon's own messages and startup errors; past 4 MiB it is moved to `daemon.log.1` when the next daemon starts.
- `~/.phonedriver/store.db` holds request traces as `events` rows (method, sanitized parameters, device, summary, `ms`, settle time) and action pictures as `actions` rows with before/after blob hashes; `--trace-screens` stores screenshots as `blobs` rows. Typed text is recorded only as a length, and so is the text of a text target. The reply's summary and an error's message are recorded as returned, so they can name elements from the screen (`tapped @e6 "Busy"`, `no element matches "Pay €49.99"`): read them before you share them. Start the daemon with `PHONEDRIVER_TRACE_FULL=1` to keep observation text and text targets, and `PHONEDRIVER_TRACE_SCREENS=1` to keep screenshots. A running daemon keeps its options: `phonedriver daemon stop` first. Events and actions older than 7 days are pruned on daemon start and every six hours.
- iOS: `~/.phonedriver/cache/runner/logs/<udid>.log` is the runner's output, and `~/.phonedriver/cache/runner/<hash>/build.log` is its first build.
- `phonedriver daemon stop` stops the daemon and the iOS runners it started, and waits up to 5 s for its process to end, on Windows too; if it has not ended, it says so and exits 1 instead of reporting success (D909). The next command starts a new one, as does the next call of an MCP server that was running (D984). A runner an earlier daemon left running (one killed with `kill -9`, for one) is ended by the next `daemon stop`, which says so; ending the runner the stopped daemon started itself adds no line (D961).
- Ctrl-C of an SDK `wait` or a `shell` ends the wait for it in the daemon too, so the next call does not stand behind it (a shell command already running on the device runs on until it ends or reaches its time limit). Ctrl-C of a `scroll --until` or `scroll --collect` ends it after the drag in progress (D523; it used to go on for up to 30 drags, and the next call waited 13 s behind them). Ctrl-C of a `batch` or a multi-field `set` stops it before its next step (D1224); the step in progress, a tap or `type` that has begun, and a replay's step run to their end, and nothing is undone or sent again. A call still queued behind another when its client left is not run. An MCP client that cancels a tool call (Esc in Claude Code, a client's timeout) gets the same, and the agent's next call runs at once: its reply's changes count from the screen the agent last saw, so they include what the cancelled call did (D1223). A daemon that is killed during a call that may have touched the device says so (`The call may have acted before it stopped. Run \`phonedriver snapshot\` to see what changed before you repeat it`); a read such as `snapshot`, `screen` or `find` does not, and so does `disconnected` on a Simulator that was shut down. A call that waited 2 s or more behind another ends its summary `· waited 4.0 s for the wait before it on this device` (D354); a read such as `snapshot`, `screen` or `find`, which has no summary, ends with the line `waited 10.0 s for the wait before it on this device`, and the JSON reply of every such call has `waited_ms` and `waited_for`. A call that did not queue is unchanged.

Exit codes: `0` done, `1` the command failed, `2` the command line is wrong, `3` a person must act on the device (unlock, trust or allow), `4` no matching device or it was disconnected, `6` an assertion failed. On a terminal, a first command that takes more than a second says what it is doing (building the runner, starting the agent).

## Reading the screen: snapshot and screen

`phonedriver snapshot` is the only screen observation read: compact text by default with `@eN` refs that the action verbs accept, or the canonical observation JSON with `--json`. `phonedriver screen capture|resolve` takes and annotates a PNG. The MCP server exposes `snapshot`, `screen`, `act` and `devices` over one daemon connection.

### `snapshot`

`phonedriver snapshot [--diff] [--interactive] [--within @ref] [--max-lines N] [--full]` prints the daemon's compact snapshot text: a header line with the device, app, keyboard, settle state and alerts, then indented element lines such as `@e4 button "Continue"`. When a System UI window such as the control center takes the whole screen, the app line names it (`System UI`) and lists only its elements, not the app's under it. On Android the app line prints the id of the package the system's Home opens alone, with no app name, so its other screens are not called the home screen. `@eN` refs are targets for `tap`, `type` and the other action verbs. `--diff` prints only what changed since the session last saw the screen (or the whole screen when nothing was seen). `--interactive` keeps only controls that can be tapped, typed into or scrolled. `--within @ref` prints that element's subtree with its own text uncut. `--max-lines N` cuts the output after N lines. The global `--no-settle` and `--timeout` control the settle wait and are the immediate-read option (`--no-settle` skips the wait). The screen is read with the global `--device` and Android `--display`. The command runs OCR automatically when the tree is empty or a WebView has no children, marking those lines `(ocr)`.

### Canonical observation JSON (`snapshot --json`)

`phonedriver snapshot --json` returns the canonical `Observation` object. The top level carries `header`, `text`, `kind`, `changed`, `settled`, `settle_ms`, optional `still_changing`, `loading`, optional `empty`, and, when elements were requested, `windows` and `elements`. The JSON is the only canonical machine observation; there is no separate tree-read shape. `--json --full` returns every raw tree node in `elements`, including hidden and non-rendered ones, in the same schema; `--full` without `--json` is refused.

`windows` is a list of `{type, package?, title?, layer, bounds, active?, focused?}`. `type` is the platform window kind such as `application`, `system`, `input_method` or `alert`; `bounds` is `{x, y, w, h}` in screen pixels on Android and points on iOS. `elements` is one flat array with `children` indices into it; each element has `ref` (an `@eN` target; absent on raw nodes from `--full`), `role`, `label`, `value`, `hint`, `id` (the Android resource id or iOS accessibility identifier), `class`, `bounds` (`{x, y, w, h}` in the same screen space), `state` (space-separated words such as `ENABLED`, `FOCUSED`, `CHECKED`, `SELECTED`, `PASSWORD`), `actions` (`TAP`, `LONG_PRESS`, `EDIT`, `SCROLL_UP`, `SCROLL_DOWN`, `SCROLL_LEFT`, `SCROLL_RIGHT`), `position`, `collection`, `source` (`tree` or `ocr`), `window` (the index into `windows`), `children`, and optional `hidden`, `off_screen` and `disabled` (each present only when true). `bounds` replaces the old `bounds` string and `center`; center is `x + w / 2, y + h / 2`. Default rendered elements are pruned and merged by the snapshot renderer; `--full` exposes the raw tree nodes with `hidden` for nodes not visible to the user, `off_screen` for zero-area or out-of-window nodes, and `disabled` when the node is not enabled.

MCP `snapshot` takes optional `device` and `json` arguments. Without `json` it returns the compact text in a text content block; with `json: true` it returns the canonical observation JSON text. Failures return text with `isError`.

### `screen capture` and `screen resolve`

`phonedriver screen capture [-a|--annotate] [-o PATH]` asks the daemon for a PNG of the screen. The daemon takes it through each platform's existing `Device::screenshot(Quality(100))` path; there is no separate display selector and no platform-specific capture backend in this command. It writes the PNG on the machine running the CLI: the default is `screenshot.png` in the current folder; `-o`/`--output PATH` names a file, or an existing directory where `screenshot.png` is written. The parent folder must exist. It prints `Screenshot written to <path>`.

With `-a, --annotate`, the daemon runs `phonedriver-vision` detection on a copy of that PNG downsampled to the device's canonical point space (screen size divided by density on Android; unchanged on iOS), with density 160 dpi in that space, and maps every detected box and label back to the physical-pixel picture before drawing. The annotated PNG is therefore the screen's pixel size (physical pixels on Android, points on iOS), draws magenta boxes and `#0`, `#1`, … labels, and appends JSON metadata after its `IEND` chunk with each label's bounds and center in those same coordinates, so `screen resolve` prints coordinates that `tap x,y` accepts. `snapshot` element bounds use the same canonical space. With `--debug`, the intermediate images remain in the point-space detection size while the final annotated PNG and its metadata are physical pixels (D1427). The tuning flags, used with `--annotate`, are:

| Flag | Default | Meaning |
|---|---|---|
| `--edge-thresh-weak` | `0.05` | Weak Canny threshold, 0 to 1 (clamped). |
| `--edge-thresh-strong` | `0.1` | Strong Canny threshold, 0 to 1 (clamped). |
| `--min-area` | `10.0` | Minimum shape area in dp². |
| `--min-rect` | `0.2` | Minimum rectangularity, 0 to 1 (clamped). |
| `--min-round` | `0.2` | Minimum circularity, 0 to 1 (clamped). |
| `--min-nested-area` | `1000.0` | Minimum parent feature area in dp² to keep nested children. |
| `--distance` | `MIN_EUCLIDEAN` | `MIN_EUCLIDEAN` or `MIN_ANISOTROPIC`. |
| `--features` | `FH` | Grouping algorithm: `GREEDY` or `FH`. |
| `--threshold` | `15` | Grouping threshold. |

`--debug` writes the intermediate detection images `screenshot.png`, `contours.png`, `shapes.png` and `all-features.png` under `debug/` beside the output and prints their paths.

`phonedriver screen resolve --screenshot PATH --string TEXT` reads the feature metadata appended to an annotated PNG and replaces each known `#N` in `TEXT` with its box center as `x y`; an unknown label is left unchanged. It reads the file on the machine running the CLI and needs no device. Without metadata it fails with `No feature data found in <path>`.

MCP `screen` takes only optional `device`, `annotate` and `resolve`. Without `resolve` it captures the screen, writes `screenshot.png` in the MCP server's working folder, and returns one image content block followed by text for warnings and `Screenshot written to <path>`. With `resolve`, for example `{"resolve":"tap #0"}`, it substitutes `#N` labels using the last annotated capture (call with `annotate: true` first); `annotate` with `resolve` is refused. The CLI and SDK keep the explicit capture options (`command`, `output`, `screenshot`), the CLI `--string`/SDK `string` resolve parameter and all annotation tuning fields.

## Device on another machine, Wi-Fi and shell

### Use a device on another machine

Put each machine that has devices in a `config.toml` (the nearest one from the working directory upward, else the one in phonedriver's home) and run `phonedriver farm up`. It needs the same `phonedriver` version on every machine and `ssh` that works without a prompt; nothing listens on any machine, and there is no tunnel to make:

```toml
[hosts.winbox]
ssh = "me@winbox"
binary = "C:/tools/phonedriver.exe"
home = "C:/tools/pd-home"
adb_server = "tcp:127.0.0.1:5037"
sdk = "D:/Android/Sdk"

[hosts.minibox]
ssh = "minibox"
```

Only `ssh` is needed; `binary` is the host's path to phonedriver (default `phonedriver`), `home` its `PHONEDRIVER_HOME`, `adb_server` and `sdk` its `ADB_SERVER_SOCKET` and `ANDROID_HOME`, and `shell` (`sh`, `cmd` or `powershell`) lets a path hold a space.

```sh
phonedriver farm up
phonedriver devices
phonedriver --device winbox/android:emulator-5554 snapshot
phonedriver farm status
phonedriver farm down
```

`farm up` connects every host at once and prints a row each: `up`, its version and how many devices, or `down` and why. `devices` lists every host's devices as `host/id`. A bare id works when only one host has it. Every command that works through the daemon takes a device of a host as it takes a local one (`doctor`, `init`, `start`, `wifi`, `ios`, device starts and copies work on the machine they run on, and say so for a `host/device`; D557): `screen capture -o`, `record`, SDK file calls, `live`, `bug`, `replay` and a scene (`--as alice=winbox/android:emulator-5554 --as bob=minibox/sim:UDID`). A path you give is on your machine: `record -o clip.mp4` writes `clip.mp4` here (the host also keeps its own copy under its `recordings/` folder for a day, as for a local run), and a file over 256 MiB is refused before it is sent. Saved runs, scenes and pixel baselines are files on your machine.

If a link drops, the next call says `host winbox is down: <why>` (exit code 4) and the link comes back by itself after 1 s, then 2 s, up to 30 s; `phonedriver farm status` shows each host. A host on another version is refused and both versions are named; a host binary older than this feature says it is too old and what to install. The live page works as for a local phone, watching the host's devices through the bridge.

The old way still works for one device: forward the host's daemon socket yourself and point `PHONEDRIVER_SOCKET` at it.

```sh
ssh -N -L /tmp/phonedriver-mini.sock:/Users/you/.phonedriver/run/daemon.sock mini &
export PHONEDRIVER_SOCKET=/tmp/phonedriver-mini.sock
phonedriver snapshot
```

Two things differ from a local run. `phonedriver screen capture` writes the PNG on the machine running the CLI (default `screenshot.png` in the current folder; `-o PATH` picks a file or existing directory). The MCP `screen` tool returns the image itself and writes its output file on the machine running `phonedriver mcp`, so it works unchanged.

### Several agents on one Android phone

Add `+` and a short name to a device id and the session works on a lane: a hidden screen of its own on that phone (Android 13 and later). Each lane has its own lease, so several agents use one phone or emulator at the same time, and the phone's own screen stays free:

```sh
PHONEDRIVER_SESSION=one phonedriver --device emulator-5554+a launch settings
PHONEDRIVER_SESSION=two phonedriver --device emulator-5554+b launch clock
phonedriver devices
```

```console
ID                       MODEL                OS                   TIER   LEASE          DISPLAY
android:emulator-5554    sdk_gphone64_x86_64  Android 17 (API 37)  agent  -              main
android:emulator-5554+a  sdk_gphone64_x86_64  Android 17 (API 37)  agent  one (idle 3s)  hidden (display 13)
android:emulator-5554+b  sdk_gphone64_x86_64  Android 17 (API 37)  agent  two (idle 3s)  hidden (display 12)
```

For MCP, give each agent its own lane in its config: `"env": { "PHONEDRIVER_DEVICE": "emulator-5554+a" }`. With one device connected, `+a` is enough. The name is 1 to 8 lowercase letters or digits. `press landscape` and `press portrait` are refused on a lane: they turn the phone's own screen (D936). A Simulator and an iPhone have no lanes, and `+name` on one is refused as such (D965). A lane closes, and the apps on it with it, when its session releases it (`phonedriver release`) or has made no call for ten minutes.

On an emulator a lane's video is two pixels a point at 15 frames a second, because an emulator's encoder is software and falls behind at full size; screenshots and text read from pixels are the same as on the main screen, and a recording of a lane is that size.

An app runs in one place at a time. If two lanes launch the same app, it moves to the second one and the first is left on its home screen, so give each lane a different app, or give one of them a user of its own (below). The clipboard is one for the phone, so lanes take turns to paste. Tried on one emulator (API 37) with two lanes beside the main screen; not on a physical phone.

#### One app under several accounts (experimental)

A lane can run as an Android user of its own, so one app runs twice on one emulator, each with its own data and account. A replay makes that user for one person:

```sh
phonedriver replay chat.steps --as bob=emulator-5554+b --as alice=emulator-5554+a --profile bob=dev.phonedriver.testbed
```

The daemon's `profile` method (`action: "new"` or `"rm"`) does the same for raw clients. It makes a clone profile of the main user named `phonedriver-<lane>` and installs the packages named; they must already be installed on the device. A device holds one clone profile, and a second lane's profile creation makes a work (managed) profile; the reply says which. One app then has up to three accounts: the main user's on the screen or another lane, and each profile's. `devices` shows the lane's user, and `launch` and `open` on it say `as Android user N`.

For a third account, bind another name to another lane and give it a `--profile` too: `--as carol=emulator-5554+c --profile carol=dev.phonedriver.testbed`.

The profile and everything in it are removed when the run that made it ends, when the lane's holder runs `release` or its MCP server exits, on `daemon stop`, when the daemon leaves after 15 idle minutes, or through the daemon `profile` method with `action: "rm"`. A lane idle for ten minutes keeps its profile until one of those. `daemon stop` during profile creation waits for it, up to 420 s. If a daemon is killed, the user stays on the device: the lane runs as it when next used, and the daemon `profile` `action: "rm"` removes it. A removal the device does not carry out is reported, and the call fails. A refused profile creation lets go of a lane it was the first call on.

Making a profile is heavy for the emulator: profile creation took 11 to 267 s (about 40 s on a quiet computer) on API 37 emulators on a Windows host, and Android's services stay busy with the new user for up to two minutes after. With one app running in it, a profile took 0.4 to 0.7 GB of a 6 GB emulator's memory, given back when removed. On a busy computer a scene has failed with apps that stopped answering or a lane that answered `disconnected`, and six times an emulator process exited: twice for a reason not found, and four times in the Windows host's NVIDIA graphics driver, each time on an emulator with profiles on it (D622, D624).

On a Windows computer with an NVIDIA graphics card, start an emulator that is to hold three accounts with its software renderer: `emulator -avd <name> -gpu swangle_indirect -feature -Vulkan`. Drawing on the card ended the emulator with Vulkan on and off; on the software renderer three accounts passed 6 of 6 runs with no fault, a small count, with replays about as long (D624).

On a profile lane, `launch`, `open`, `app stop`, `clear` and `uninstall`, `grant`, `revoke` and the app's logs act in the lane's user. A checkpoint of app data, `storage`, `perf`, `drain`, `files`, `setting`, `env`, app install, `notifications`, `page`, `where`, and `launch --jump` are refused there, because they would read or change the main user. `camera`, `location` and `network` change the emulator's hardware, which every user shares. `shell` runs as the main user. A crash of the same package under the other user can be reported on the lane. The agent's paste reaches every profile, so the main user and the profiles see each other's clipboard.

Refused: a device without a lane; a device whose `pm get-max-users` is 1; a third profile on one device; iOS. Decisions D615 to D624.

### Android over Wi-Fi

An Android 11 or later phone on the same network needs no cable. On the phone, turn on Developer options, then Wireless debugging. `phonedriver wifi pair` shows a QR code in the terminal (the flow Android Studio uses):

```sh
phonedriver wifi pair
```

On the phone choose Wireless debugging, then Pair device with QR code, and scan it. phonedriver finds the phone on the network, pairs, connects, and prints `connected: android:192.168.1.20:41233`. It waits 2 minutes for the scan. Exit code 3 means nobody scanned; 1 means adb's mDNS is unavailable or pairing failed, and the message says what to do. Tested on a HONOR X8 (Android 13).

If the QR does not work (the phone and computer are on different networks, a guest network, or a router that blocks mDNS), pair with the code instead. On the phone choose Pair device with pairing code. Then:

```sh
adb pair 192.168.1.20:37099
adb connect 192.168.1.20:41233
phonedriver devices
```

The first address and the six-digit code are on the pairing screen; the second address is on the Wireless debugging screen (the port changes each time wireless debugging is switched on). The phone then appears as `android:192.168.1.20:41233`. If it shows `offline`, `phonedriver doctor` says what to check.

#### Away from your Wi-Fi

Wireless debugging works only on the Wi-Fi it was switched on for. To use a phone from anywhere you can reach it, for example over [Tailscale](https://tailscale.com), switch the phone to classic adb over TCP while it is connected by cable or already over Wi-Fi:

```sh
phonedriver wifi untether
```

It lists the phone's addresses (`wlan0 (Wi-Fi)`, `tun0 (Tailscale)`), stops if the phone is on mobile data only, runs `adb tcpip 5555`, connects to the first address that answers and prints `connected: android:<ip>:5555`. With more than one device pass `--device android:<serial>`. Tested on a HONOR X8 (Android 13). On a Mac, an adb server that macOS keeps off the local network is restarted by both commands. A phone connected in more than one way is one device: see [One phone, several connections](#one-phone-several-connections).

This is opt-in on purpose. adb then listens on port 5555 on every network the phone joins, until it reboots. A new computer still has to be allowed on the phone's screen, but do this only on networks you trust, or with Tailscale on both ends and the phone's other networks untrusted. `adb -s <ip>:5555 usb` or a reboot turns it off. See decision D30.

### One phone, several connections

A phone or emulator that adb lists more than once (a cable and Wi-Fi, the TLS port and port 5555, `emulator-5554` and `adb connect 127.0.0.1:5555`) is one line in `phonedriver devices`, with one lease:

```
ID                     MODEL                OS                   TIER   LEASE
android:emulator-5566  sdk_gphone64_x86_64  Android 17 (API 37)  agent  -
android:emulator-5566 is also connected as 127.0.0.1:5567
```

`--device` takes either name. The id is that of the first connection phonedriver opened, else the cable or the emulator's own name, then an address, and it does not change when that connection goes while another is listed (`devices` then says `is driven over ...`).

When the connection in use goes and another is there, the session carries on over it: refs, the lease and a lane's hidden screen with the apps on it are as they were, and the first reply afterwards ends with `moved from emulator-5566 to 127.0.0.1:5567` (`--json`: `moved`). A call that only looks, or that had sent the device nothing yet, is carried out over the other connection. One that may have reached the device is not sent twice: a `type` is answered by its field, as in [A connection adb drops](#a-connection-adb-drops), and anything else fails `interrupted` (exit code 4) and says so:

```
error: the connection to android:emulator-5558 dropped during this tap (device android:emulator-5558 disconnected): it may or may not have landed, and it is not sent again; moved from 127.0.0.1:5559 to emulator-5558
hint: Check the message, or run `phonedriver snapshot` to see the screen. Send only the part that did not land. Do not repeat the whole call, because it can repeat the part that did land.
```

A `type` cut the same way answered:

```
ok typed into @e32 · the connection dropped, and the field already held the text · moved from emulator-5558 to 127.0.0.1:5559 · verified
```

A connection that stalls without closing, as Wi-Fi does when a phone walks away, is given up after about 5 s of a call waiting on it, when another connection of the phone still answers. The move waits for the new connection's first picture: on API 37 emulators on a Windows PC it took about 0.15 s on a quiet one and 1 to 2 s, once 9 s, with the guest load between 5 and 10. If the agent did not survive (more than 10 s with no connection), the line adds that the hidden screen is new and empty; when the agent is replaced over the same connection, a reply says `the agent on <connection> was replaced` (D930). With one connection nothing changes: a drop is retried as before.

A cut call says which check shows whether it landed (a `files` listing for a push), and a cut `batch` which steps ran (D933, D934). A push is written beside the file's name and moved there once whole, so a cut one leaves nothing under the name; a hidden `.phonedriver-part-…` file can stay in the folder (D935). A `files` transfer on a stalled connection is given up like any call (D932).

Connections are folded only on proof: the same serial number, the same boot id, and a shell started over one found over the other. Emulators of one version share a serial number, and copies of one saved state share the boot id too, so the third is what tells two devices apart. Anything that cannot be asked stays a line of its own. Both connections have to be listed together once, by any command, before one can stand in for the other, and again after either of them dropped, since adb can take an address up again reaching another device (D928). While a device is held that happens by itself a few seconds after the connection is back; if the other one goes before then, the lanes on it are lost. Each connection is also asked which running device it reaches every time it is opened, the one the device is named after too, and nothing is started on another (D935). Android only, seen on emulators with two connections; with a phone's cable and Wi-Fi it is not proven. Decisions D817 to D824, D928 to D935.

### Settings by key

On Android 17, the Settings app answers the shell user's `cmd app_function` calls, and phonedriver uses them so an agent can change a setting without opening its screen:

```
phonedriver setting find dark theme                          # keys, what each accepts, and screens
phonedriver setting get dark_ui_mode/dark_ui_activated       # dark_ui_mode/dark_ui_activated = false
phonedriver setting set dark_ui_mode/dark_ui_activated true  # ok dark_ui_mode/dark_ui_activated = true
phonedriver setting find "dark theme|media volume"           # several searches in one call
phonedriver setting set <key> <value> <key> <value>          # several writes in one call
phonedriver setting open dark_ui_mode                        # shows that settings screen
phonedriver setting open "Dark theme"                        # the same screen, by the title it shows
phonedriver setting restore [<key>...]                       # writes back what your writes replaced
```

The API 37 emulator lists 182 settings on 196 screens; 105 can be written. A write answers with the value the device reports afterwards, and a refusal carries the device's reason. A setting the device marks as needing its user's confirmation (NFC, mobile data, the camera and microphone switches) is written directly. Older Android, iOS and the Simulator answer that the device has no settings by key: use `shell` there. Decision D57.

**Putting settings back.** The first write of a key answers `ok <key> = true (was false)`, and the daemon keeps that first value in the `settings_before` table of `~/.phonedriver/store.db`. `setting restore` writes every kept value back and prints a line for each: `ok <key> = false (was true)` for one it restored, `<key> = false already`, or `kept <key> = 2: someone changed it since phonedriver did (before that: 5)` when the value is no longer the one phonedriver left, which stays. `setting restore <key>` restores that key only. Nothing is restored on its own, because the change may be what you asked for: `release` lists what is still changed. The record lives in `store.db`, so a restore still works after the agent or the daemon that made the change has died. Settings changed with `shell` or by tapping through screens are not recorded. Decision D120.

### Logs and crashes

On Android, the SDK `logs` call returns the last 20 log lines of the app in front (`app` names another, `grep` filters, `head: 0` keeps all lines, `since: 300` reads five minutes back) and, first, its last crash. With no `grep` and no `head` it leaves out the framework's own lines below a warning (`I/HWUI`, `D/InsetsController`, `I/Surface` and the like, about ten tags) and says how many: `… 17 framework lines left out (a grep or a head brings them back)` (D1204). A `grep` that matches nothing says what it searched and what widens it: `no line of 228 from com.example.launcher (the app in front) in the last 60 s matches "pickup"; \`app\` reads another app`, or `...; \`since\` reads further back` when the app was named (D1203). An action during which the app in front crashed carries the crash in its own reply, an `open` of an address included, also one that started an app which was not in front (D630, D632; `launch` has its own words, below):

```
ok tapped @e6 "Busy" · new screen
alert android: "phonedriver testbed keeps stopping"
...
crashed: dev.phonedriver.testbed stopped during this action: android.app.RemoteServiceException$CrashedByAdbException: shell-induced crash at android.app.ActivityThread.throwRemoteServiceException(ActivityThread.java:2581)
hint: Run `phonedriver bug --text` for a crash report. The SDK `logs` call prints dev.phonedriver.testbed's last log lines.
```

In a `batch` the lines stand under the step during which the app crashed, and the JSON reply has them as that step's `crashed` (D836). A `set` action or a batch step that fails carries them with the failure.

**Pushed by the device (Android): on for emulators, off for physical devices.** On an emulator Android tells the daemon as it happens: the agent holds Android's activity controller, which the system calls when an app crashes or stops answering, so the reply needs no read of the log (D681, D682), and a tap that reaches a new screen skips that read (about 47 ms median on an API 37 emulator, D1145). It takes the controller only while no other tool holds it (`am monitor`, `monkey`), never replaces or clears theirs, and gives its own back when the agent ends after the daemon's goodbye (D1146); `doctor` has a `crash watch` line. A physical device is left off: Android waits for the controller at every activity start and resume while holding its own locks, so a stall there can end with Android's watchdog restarting the phone's system, apps and all. Hour-long soaks with it passed on emulators drawing in software; on an emulator drawing on a loaded host's graphics card the system was restarted, with it and without it; no physical phone has run it (D685). Start the daemon with `PHONEDRIVER_CRASH_PUSH=1` to have a physical device push too, or `PHONEDRIVER_CRASH_PUSH=0` to turn it off everywhere (stop a running daemon first with `phonedriver daemon stop`: it keeps the setting it started with). An emulator reached over TCP (Wi-Fi debugging) counts as physical.

With it on, an app that stops answering is named in `crashed:` too, and an `act` or SDK `wait` still reading its screen ends there instead of when the app answers again. One declared between two calls is said by the next action:

```
ok tapped @e34 "Cancel" · no change: the app drew the press and nothing after it
not responding: dev.phonedriver.testbed stopped answering before this action, and no reply has said so: Input dispatching timed out
hint: Run `phonedriver snapshot` to see what is in front now. If Android shows an "isn't responding" dialog, use its buttons to close the app or wait.
```

A crash or hang that happened between two calls is said by the next action on that app, within a minute, as `before this action, and no reply has said so`: an action asks about the app in front before it, the app it launches and the app in front after it, and one that fails prints it after its hint. A read such as `snapshot` or `find` does not use it up (D835). A `batch` runs no step after one whose app stopped answering, and neither it nor a `set` reads that app again before it replies (D834). Android declares an app unanswering only when it leaves input or a broadcast waiting, so a blocked app that nothing was sent to is not named. There is one activity controller on a device: while another tool holds it (`am monitor`, `monkey`), phonedriver leaves it alone, reads crashes from the log after an action as before, names no hang, and `doctor` says so; it takes the controller within 15 s of the other tool's end. A tool that takes it while phonedriver holds it is noticed within 60 s. Until then a crash is still read from the log, since an app that gives way to another with no word from the system is checked, but a hang is not named.

On an iOS Simulator the reply says `crashed:` when an action leaves the home screen in front and the app's process is gone (D393). An iPhone's logs cannot be read. Decision D58.

A `launch` whose app is not in front once the screen has settled, or sits under Android's dialog for its crash, says so at the end of its first line. When the app's crash is in its crash log:

```
ok launched Clock, but Clock crashed at start. Run `phonedriver bug --text` for a crash report. The SDK `logs` call prints the app's last lines. · new screen
```

On an iOS Simulator the crash comes from the report macOS writes under `~/Library/Logs/DiagnosticReports` (the newest one for the app since the launch began): the exception and the first frame in the app's own code, with no app log reader to point at, since a Simulator's logs cannot be read:

```
ok launched Testbed, but Testbed crashed at start: EXC_BREAKPOINT (SIGTRAP) in AppDelegate.application(_:didFinishLaunchingWithOptions:) · new screen
```

macOS writes that report some seconds after the crash, so the reply reads the Simulator's own log first. An action or a launch whose app died on a crash signal says so at once, and `bug` adds the function once the report is there (it waits up to 40 s after the action for it):

```
ok tapped @e37 "Send" · new screen
crashed: dev.phonedriver.testbed stopped during this action: exited on SIGTRAP (from the Simulator's log; macOS's report with the function is not written yet)
hint: After macOS writes the report, run `phonedriver bug --text` to see the function.
```

A replayed step carries the same words (`3. tapped @e37 "Send" · crashed: exited on SIGTRAP (…)`). An app the log says is alive, was force-quit (`simctl terminate`, the app switcher) or ended by calling `exit` is not called crashed, and no report is waited for (D660). One that ended some other way (a SIGKILL) and is gone from `launchctl list` is called crashed with `the app's process ended during this step; macOS had written no crash report yet` (D393). The app of a `bug` report is then the app that crashed. A physical iPhone has no such report or log on the Mac, and a crash after the reply is not caught. Decisions D356, D605, D660.

When no crash was logged, the line ends `` , but {name} is not in front after {s} s. {package in front} is in front. It is still starting, or it quit at start. Run `phonedriver snapshot` to see which ``. A screen of another package in the app's own task, as Settings' search is, is the app in front, so `launch Settings` over its search succeeds (D979). The crash dialog is recognised by its ids, not its words, so a device in another language gets the same reply with the app's name in that language (`…, but Horloge crashed at start` in French). An app that crashes after the reply is not caught: the next `snapshot` shows the launcher or the dialog. Decision D314.

### App shortcuts: `launch --jump` (Android)

An Android app can offer shortcuts, the entries its home screen icon shows on a long press. `launch` on the command line ends with the ones it can start:

```
$ phonedriver launch Clock
ok launched Clock · new screen
…
jumps: New alarm · New timer · Start · Screen saver
$ phonedriver launch Clock --jump "New alarm"
ok launched Clock at "New alarm" · new screen
…
```

One call lands where the menu path would take several. An app that is not in front is opened first, then the shortcut is started: Android drops a shortcut's start while its app shows nothing. The list is read from the device each time, so there is nothing saved to go stale. A shortcut can lead into another app: Phone's `New contact` opens the Contacts editor, and the first line says so, `ok restarted Phone at "New contact", and com.google.android.contacts is in front · new screen`. `--jump` takes a short label, else a long one, compared as text is read (`wi-fi` starts `Wi‑Fi`). The line lists up to five names, in a launcher's order, and says how many more there are. `--restart` stops the app first; a saved run keeps the `--jump`.

A jump is refused, with nothing done, when the app has no shortcut of that name (the reply lists them), when two share the name (it names their long labels), when the app disabled it. On iOS `--jump` is refused: iOS gives no way to list or start another app's shortcuts from a computer, and `launch` prints no `jumps:` line. Decision D572.

### Typing on an iOS Simulator

Keys name no point and go to whatever has the keyboard, so the app in front is asked for again before the erase of a `type`, before its text and its Enter, and before a `press` of a keyboard key; a different app ends the call with the same refusal, and the Home Screen's own search opening Spotlight is not one. **A switch that is under way as the keys go can still take them:** the Simulator names the app it is leaving for a moment (Contacts launched 0.2 to 0.7 s into a `type`, iOS 26.5). The reply then says `NOT verified: <app> came to the front while this was typed`; look at both apps before typing again. Decision D566. A field with more than 32 characters is emptied by selecting all and deleting once. A Simulator drops the first such key after an app starts, and the delete then takes one character; when the field still shows old text, the erase is sent once more (D627).

**A secret on a Simulator is not typed.** `type --secret` sets the value on the aimed app's own text field, so no key carries it and an app that comes up meanwhile gets none of it. It works on single-line, search and password fields. A web page's field cannot be set, nor a multi-line text view (which keeps a set value from its app), and nor can a secret be added to a password field that already holds text, since that reads only as dots: those are refused, with nothing typed. `PHONEDRIVER_SIM_SECRET_KEYS=1` where the daemon runs types such secrets as keys instead, as any text, and the reply says an app that came up could have received them. The same goes for a Simulator whose accessibility translator cannot be used. A physical iPhone and an Android device type a secret as before. Decision D625.

XCTest on a Simulator writes what it reads to the Simulator's log, a plain field's value included. phonedriver turns that subsystem (`com.apple.dt.xctest`) off before its runner reads there, and resets it when it releases the Simulator. A daemon that was killed releases nothing, so the next daemon to start, and `phonedriver daemon stop`, put the subsystem back where this home turned it off; the setting file of a Simulator that is shut down is removed. `doctor` has an `xctest log` line for a Simulator where it is off, and says whether phonedriver turned it off; `xcrun simctl spawn <udid> log config --subsystem com.apple.dt.xctest --reset` puts it back by hand (D633, D634).

Other text longer than 16 characters is sent to a Simulator in runs of 16, and each run after the first is sent only once the field has grown by the last one, so an app that comes up mid-way takes at most 16 characters. The call stops there and says how many were sent; nothing follows, `--submit`'s Enter included. A field that rewrites or cuts what is typed into it stops the call the same way. Past a tab or a line end only the app in front is asked for. Decision D626.

### Rows iOS lists and does not show

XCTest lists some rows that are not on the screen. phonedriver leaves them out of what is shown, so checks, assertions, `tap` and `scroll --until` do not count them: what a row wholly off the screen holds (Settings' Add Language list put 2,161 elements of 43 pages at its top corner, D962), and, on a Simulator read through the runner, the rows of a list that an app hides under a view of its own, such as Settings' search showing `No Results` (D964). The second is proven on a Simulator only.

Three limits, seen on an iOS 26.5 Simulator:

- In Safari with its toolbar collapsed, a tap on a link in the bottom strip only expands the toolbar and still replies `ok tapped`: scroll the link higher, or tap again.
- After a contact is deleted, Contacts' list can keep that contact's section in a screen read, as a group with an empty cell.
- `bug` can still say macOS has not written its crash report while the `.ips` is already in `~/Library/Logs/DiagnosticReports` (Photos, 30 to 60 s after the crash): run it again later, or read the file.

### Reading a whole list

`scroll down --collect` scrolls a list a page at a time and prints every row it passed, each once and in the list's order:

```
$ phonedriver scroll down --collect
ok collected 22 rows in 3 scrolls down: the list ended · new screen
  button "Google" "Services & preferences"
  button "Network & internet" "Mobile, Wi‑Fi, hotspot"
  …
  button "Tips & support" "Help articles, phone & chat"
screen now:
…
```

A row is its rendered element line without the `@ref`, followed by the lines of what it holds (`button "Dark theme" "Will turn on when Bedtime starts", switch "Dark theme" off`). `--collect 60` stops at 60 rows (100 when no number is given); it also stops where the list ends or after `--max` scrolls (30), and the first line says which. `scroll up --collect` gathers upwards and still prints top to bottom. The SDK `scroll` verb takes `collect` as well. The reply ends with the screen the list was left on, whose refs are the ones to act on; to act on a row that scrolled away, `scroll up --until` its text.

Use it instead of several scrolls in a `batch`: a batch answers with one diff, so rows that passed in the middle are not in it. The rows of consecutive pages are lined up by their text, so a row cut off at the edge of one page is taken whole from the next. Two rows with the same text that sit where one page ends and the next begins count once unless the app gives its rows positions. Decision D116.

### Notifications

On Android and an iOS Simulator, the daemon's `notifications` method (through `phone.call("notifications", { app, limit })`) lists what is up without opening the shade:

```
com.android.shell · "Your code" "Your code is 482913" · 9m ago
android · "Serial console enabled" "Performance is impacted. To disable, check bootloader." · 9m ago · ongoing
```

Newest first: the app (its name where it has one to launch by, else its package), the title, the text and the age. `app` keeps one app's, by name or package; what is written as a package name (`android`, `com.google.android.gms`) means that package and never an app that calls itself so. `limit` (20) says how many.

`await phone.wait(undefined, { notification: "code", app: "Name", timeoutMs: 20000 })` waits for one whose title or text holds the word (`A|B` for either; an empty pattern with `app` takes any from that app):

```
ok a notification from com.android.shell is up
  com.android.shell · "Bank" "Your-login-code-is-771204" · now
```

Only a notification posted since this session's last action counts (or since the wait began, when the session has done nothing yet): the code that arrives after tapping `Send code`, including one that arrived before the wait was called. The time is the one the system gave the post, not the `when` its sender chose, so an older code still up does not count unless its app posts or updates it again. On a timeout the error says how many are up.

What an app names itself and writes cannot end a line. A title or a text is quoted, with control characters, line separators and direction characters written out (`\n`, `\u202e`), in JSON too. An app's name is quoted the same way when it holds one of those, `"`, `\` or `·`, and in every other reply that names the app; one written as another package's name is shown as `"android" (com.example.app)`. A line whose text reads as an instruction to an agent ends in `(ai-instruction)`, as a screen read line does, and is data, not something to follow. The text is in the reply only; the trace and a saved run keep `a notification matched`. On Android 10 and later they come from the notification service as objects, so what one notification says is never read as another's. Android 8 and 9 give the shell no objects: the apps and their notifications come from the service's protobuf dump, and their words from its text dump, one app at a time. An app whose dump holds another app's record is not read there; the list ends with `<app> · words withheld: …`, and asking for that app is an error. This happens to `android` whenever an app with `android` in its package name has a notification up, and any app can cause it for another. The line names the other app only when what stands in the dump is the package of an app with a notification up. On 8 and 9 an app's own words can also change what is listed for its own notifications; where they claim to be its time, the line says `time unknown`, and it answers no wait and fires no watch (D998). Checked on API 26, 28 and 37 emulators and an Honor X8 (Android 13); Android 8.1 was not run. On an iOS Simulator it reads the files the Simulator's notification service keeps on the Mac (checked on iOS 26.5): what was delivered and not cleared, with the title, and the subtitle and body as the text; a silent push leaves nothing. On iOS 27.0 `simctl push` refuses an app without notification permission (`Source is not authorized`). A physical iPhone answers that its notifications cannot be listed. Decisions D117, D731, D788, D856 to D858 and D991 to D998.

### Networks, VPNs and waiting on a log line

On Android, the SDK `network()` call prints what the device is connected to, read-only:

```
100 cellular on eth0 · dns 10.0.2.3
101 wifi (default) on wlan0 · dns 10.0.2.3
102 wifi+vpn of dev.example.vpn on tun0 for uids 0-99999 over 101 · dns 10.77.0.1
always-on vpn none
lockdown off
not given: private DNS
```

Each line is a network the platform lists as connected: its id, transports (`wifi`, `cellular`, `vpn`, ...), the system default, and its interface and DNS servers. A VPN names the package that owns it, the user id ranges whose traffic it carries and the network it runs over. Below them come the always-on VPN app and its lockdown setting and the private DNS mode, from the secure and global settings. A field the platform did not give is listed after `not given:` and is not guessed; an emulator with `private_dns_mode` never set says so. The default is the system's default network: with a VPN up it stays the Wi-Fi or cellular network under it, and the VPN's `uids` say whose traffic goes through the VPN. `phone.network()` returns the same fields as `.data` (decision D99). The read works the same on a physical Android phone; it was only run on an emulator.

`wait` also waits on the VPN and on the log:

```ts
await phone.wait(undefined, { vpn: "up" });
await phone.wait(undefined, { vpn: "down" });
await phone.wait(undefined, { log: "tunnel up|handshake", app: "My VPN" });
```

`vpn: "up"` and `vpn: "down"` read the network state once a second. `log` follows the log from the moment the wait begins (a line that was already written does not count) and returns the first line that holds one of the `|`-separated words, ignoring case; `app` keeps only that app's lines. The reply quotes the line: `ok log line: I/pd016   ( 5750): pd-016-check`. Lines can hold secrets, so the reply is masked like every other (decision D70). On a timeout the error says what was last seen: `timed out after 3189 ms waiting for the VPN to be up; last seen: cellular, wifi (default)`, or `waiting for a log line with "x" (164 lines arrived, none matched)`. Matching is on the whole line, so a pattern that also appears in a command line `adbd` logs (the `shell` that wrote the line) matches that first. Android follows `logcat`; the iOS Simulator follows `log stream` at debug level, run the way `shell` runs programs, with `app` scoped to the app's process; a physical iPhone or iPad answers that its log cannot be followed. On iOS `network` and `wait` with `vpn` answer that the device's networks cannot be read.

A VPN app asks for consent the first time it starts a connection: a "Connection request" dialog from `com.android.vpndialogs`, which phonedriver reports like any system dialog (`alert com.android.vpndialogs: "Connection request"`) and `tap OK` answers. On an emulator you can skip it: `phonedriver shell "appops set <package> ACTIVATE_VPN allow"` pre-authorises the app, so the dialog never appears (checked on an API 37 emulator: with `default` the dialog came up, after `allow` the VPN connected with no dialog). `appops set <package> ACTIVATE_VPN default` takes it back.

### Screens with no element list

A web view with accessibility off, a Flutter screen or a game gives no list of elements. When an action or a screen read meets such a screen, it first reads it again for up to 2 s, since an app between two screens lists nothing for a moment (D919). The daemon then reads the screenshot's text on the machine the daemon runs on and adds the lines it finds, marked `(ocr)`; `tap "Send"` taps one. `snapshot --json --full` returns the raw tree nodes without OCR elements; the daemon `snapshot` method with `pixels: true` (through `phone.call("snapshot", { pixels: true })`) asks for OCR text on any screen. macOS and Windows use the text recognition the system ships. Linux uses Tesseract when the `tesseract` program is on the `PATH` (`apt install tesseract-ocr`); without it, the call answers that pixels cannot be read and names the package. Decisions D61, D64 and D65.

### A web page that is not in the tree yet

A web view can be on the screen before its page reaches the accessibility tree: on an iOS 26.5 Simulator read through XCTest, the first read after an app opened its web view held the web view and nothing readable in it, and the page came about 700 ms later. There, when a screen read finds a web view with no text in it, it reads again for up to 3 s. If no text has come, the reply ends `the web view has no readable text: its page may be loading or a picture; snapshot again or take a screenshot`: a page that is one picture (a canvas, a map, a chart) never gets text, and `phonedriver screen capture` shows it. Each app costs that wait once per session; coming back to the page later answers at once, with the same line (decisions D277, D283). Android devices, physical iPhones and Simulators read without XCTest do not wait: nothing has shown their pages arriving after their web views.

### Screens too deep or too large to read whole

XCTest reads at most 62 levels of an iOS app's tree at a time, and React Native nests deeper. The runner reads again below each element on the last level, up to 32 more reads per screen read, so a screen 120 views deep comes back whole in one read (the Simulator's testbed; no React Native app was run with this). What those reads do not reach is not listed, and the read ends with `hint: This screen was read in part, so some elements are not listed. Run \`phonedriver screen capture\` to see the whole screen. To tap a point on the picture, run \`phonedriver tap x,y\``. An iPhone or iPad read without the runner says the same when its reader stops at 400 elements, 40 levels or its time limit. On the Simulator, a screen past 4,000 elements or 80 levels of the accessibility tree is handed to the runner. Android reads up to 10,000 nodes: a screen with more is cut there and the read ends with `hint: This screen has more than 10000 elements, so only the first are listed. Run \`phonedriver screen capture\` to see the whole screen. To tap a point on the picture, run \`phonedriver tap x,y\`` (decision D1205; the largest screen on file has 1,164). Decisions D4 and D243.

### React Native and Flutter apps

Two test apps, `testbeds/react-native` (React Native 0.88.1) and `testbeds/flutter` (Flutter 3.50.1), were driven on the Android emulator; iOS was not run. The counts below are from their own logs (D271).

- **Taps.** A tap by ref and by id landed 20 of 20 times on each of six buttons in both apps, and by text on the five with text, a button with no press feedback included. A React Native `testID` and a Flutter `Semantics(identifier:)` are ids: `tap '#save'`. A Flutter `Key` alone does not reach the accessibility tree. React Native's `Button` reads in capitals (`PRIMARY`), as Android draws it.
- **Snapshots.** Every control on the screen had a line in both apps, a button 60 views deep and a React Native web view's link and field included. A control with no label shows its id (`button #icon_star`) when the app gave it one.
- **Typing.** `type --into` was verified in both apps. A Flutter text field ignores a paste; `type` then sets the text (D273), a secret with the sensitive flag and never key by key, and an `--append` as what the field held and the new text (D278). A Flutter password field shows the text as dots once it is set, and is verified by its length.
- **Forms.** The `set` action takes a control by the text a person sees beside it: React Native's `Switch` with its `Text` to the left, a slider or a picker under its `Text`, in one parent (D279, the rule `check` reads a value by). Flutter's slider, whose node is only its thumb and says its share in its description, is measured by one drag of the thumb. A control with no text beside it in its own parent is reached by its ref or id.
- **Tabs.** Flutter's navigation bar names a tab `Form · Tab 2 of 5` (its label is two lines). `tap "Form"` finds it: a text that equals one line of a label matches when no whole label does, and a word inside a line does not (`tap "For"` finds nothing) (D280).
- **Late screens.** A sheet that rose 600 ms or more after a React Native tap was not in the reply, 0 of 10, though the app showed it. A tap that drew only its press, or nothing on a control, now watches the screen about 1.3 s in all, and the sheets at 600 and 1,000 ms after a `TouchableOpacity` or a `Pressable` without feedback are in the reply 39 or 40 times in 40 (D296). On a slow or loaded device a sheet that comes about a second after a tap can be missed, and the reply usually reads `no change`: the native testbed's sheet 1,000 ms after a tap was in the reply 35 times in 35 at guest load under 7 and 46 times in 55 at load 5 to 8, where the emulator drew it up to 2.2 s after the tap. A miss is a change in the tap's first half second, which ends the call before the sheet, or a sheet the app draws seconds late; a reply that says the video was behind the phone may be followed by more. A sheet later than that is answered `no change after N ms`; `wait "Close sheet"` or `snapshot` finds it. In the Flutter app the same sheets are in the reply 10 of 10.
- **Starting.** `launch` waits up to 10 s for the app to draw something to read or tap; an app that draws sooner is answered when it does. When the 10 s pass first, the reply says `… has not drawn its first screen after 10 s` (D281). A React Native debug build with dev support on waits for its Metro server before it draws. React Native's debug manifest asks for `ACCESS_LOCAL_NETWORK`; on Android 17 its prompt came at every start, and `--expect alerts:deny` answers it. On an Android emulator a `launch` also waits, up to 3 s more, until the app's own window lists something: Flutter listed its elements up to about 4 s after its drawing went quiet, and before this wait 8 of 20 cold launches of the Flutter testbed on a worn emulator answered `this screen gives no element list` (D289).

### Accessibility problems on a screen

The SDK `assertAudit()` (`assert_audit()` in Python) checks the screen's accessibility problems and throws `AssertFailed` when there are any. The reason reports the number of findings and up to three of them (`+N more` for the rest):

```
error: assert failed: the audit found 2 findings: @e15 searchbox "Search": 336x38pt, under 44x44pt; @e16 button "Dictate": 17x22pt, under 44x44pt
```

Two checks, from the element list alone: a control (a button, field, switch, tab or anything that can be tapped or typed into) with no label, hint or text inside it, which a screen reader has nothing to say for (`@e1 button: no name a screen reader can say`); and a tap target smaller than 44 by 44 points on iOS or 48 by 48 dp on Android, reported in dp (pt on iOS), the size Apple's and Google's guidelines ask for. A target cut off by the screen's edge or by the list around it, and a link, are not measured. Decision D90.

The daemon's `snapshot` method accepts `audit: true` for the detailed audit text and `source: true` to add a `fix:` line under a finding on an Android view that a layout declares: for example `set android:layout_width to "48dp" (it is 24dp)` on a view narrower than 48dp, or `add android:contentDescription="Share"` on an unlabeled view. A fix is printed only when it is certain; nothing in your files is touched. Decisions D500 and D501.

### Back on a web page (iOS)

On an iPhone or iPad, `press back` taps the navigation bar's back button when there is one. Otherwise, on a web page, it taps the page's own link or button named `Back` or `Go back` (`via page-back`). With neither, it sends the left-edge swipe (`via edge-swipe`). On iOS 26.5 Simulators, web views did not go back from that swipe: the testbed's, which allows the gesture, through nine variants of it, and Safari's (decisions D260, D270). When the swipe over a web view changes nothing, the reply says so in one line: `ok pressed back via edge-swipe · no change: the page did not go back from the edge swipe; tap a link on the page that leads back, or open the previous page's address`. In Safari `back` taps Safari's own Back button. On the test iPhone (13 Pro Max, iOS 27.0.1) the testbed's web page did not go back from the swipe either, 5 of 5, and each reply said so; Safari was not tried there.

### Reading the screen inside a batch

A batch answers with one diff, so a line that did not change (the error a form still shows) is not in it. A `snapshot` step reads the screen where it stands and puts its lines under its line; `find` keeps the lines that match:

```
$ phonedriver batch 'type "@" --into @e43' 'tap @e47' 'find "@e43|@e48"'
ok 3 steps · no element changed
1. typed into @e43 · verified
2. tapped @e47 "Create account"
3. read "@e43|@e48"
   @e43 textbox "@" focused
   @e48 text "Password must be at least 8 characters"
```

The `snapshot` step touches nothing and does not wait: it reads the screen the step before settled. A whole read leaves out the device line, and when it is the last step and the screen is new, the screen is printed once, under it. The batch's own words (`no element changed`, `new screen`) and its diff stay those of the actions (D1190).

### Reading a value

The SDK `check(target, { equals, as })` call and a `check` step read what the screen shows for a label and touch nothing:

```ts
const reading = await phone.check("Network & internet");
await phone.check("Brightness level", { equals: "0%" });
```

```
ok "Network & internet" = "Mobile, Wi‑Fi, hotspot"
ok "Dark theme" = "off"
error: "Brightness level" shows "83%", not "0%"
```

The value is, in this order: `on` or `off` for a switch or checkbox; a field's text; the second text on the element's own line (a settings row's summary); the rest of a label that holds the text and more (`Total: €24.99`); the text on the same row to its right, or the plain text right under it. A value cut from a label (`Last tap: b4` gives `b4`) also matches `equals` given as the whole label, and the failure line shows the whole label when that is what was asked for. An element that is there with nothing to read answers `"Order placed" is shown`. A text that names a row and the switch inside it reads the switch. In a web page, a dropdown or a date field is read by what it holds, not by its name (D980). A password field is never read. `equals` compares without regard to case or runs of spaces and fails with `NotAsExpected` when the screen says anything else. `as` adds the name to the line, for a script that reads several.

Its use is inside a `batch`, where it saves a model turn and stops a flow that went wrong before the next tap:

```
phonedriver batch 'tap "Checkout"' 'check "Total" --equals "€24.99"' 'tap "Pay"'
```

In a JSON batch the same check is `{"kind": "check", "target": {"text": "Total"}, "equals": "€24.99"}`. A check is saved by `save` and replayed, so a saved run can prove a value and not only that a text is somewhere on the screen. A value that looks like an instruction to an agent is marked `(ai-instruction)`, as a screen read line is. Decision D113.

#### A value that has to come back: `check_same`

A `check` step of a batch can name the value it read with `as`, and a later `check_same` step of the same call reads a target and holds it to exactly that value. So a change and its undo are one request: read the total, change it, undo the change, and prove the total is back:

```json
{"steps": [
  {"kind": "check", "target": {"text": "Total"}, "as": "before"},
  {"kind": "tap", "target": {"text": "Plus"}},
  {"kind": "tap", "target": {"text": "Undo"}},
  {"kind": "check_same", "target": {"text": "Total"}, "from": "before"}
]}
```

That is one tool call, one reply:

```
ok 4 steps · new screen
1. "Total" = "10" · before
2. tapped "Plus"
3. tapped "Undo"
4. "Total" = "10" · the same as step 1 read
```

When the total is not what step 1 read, the batch stops at that step and says what the screen shows: `step 4 of 4 failed: "Total" shows "11", not "10"`. Nothing is touched by the `check_same` step itself.

The comparison is exact: nothing is folded, trimmed or interpreted, so `€24.99` is not `€24.99 ` and not `€24.98`. The value compared is always one a read of this screen made, never text from the request, and a reading the device cut short (a value that ends with `…`) is refused rather than compared, because the part it hides is the part two readings would differ in.

A name belongs to the one call that made it: it is bound by a `check` step earlier in the same `batch`, never by an earlier call, and each name is bound once. A step that reads a name no earlier step bound, a name bound by a later step, a name bound twice, a point instead of an element, and a reading past the eighth in one batch are each refused whole before the first step runs, so nothing is typed or tapped on the strength of a plan that cannot be kept. A daemon older than the step keeps no `check_same`, and says so in its greeting, so the whole batch is refused on this side before it is sent, naming the command that restarts the daemon; no other call pays for the greeting, which is the one the client already makes. A refused `check_same` stops the batch where it did. Decision D1325.

On iOS an element's value is handed over as its first 512 characters (UTF-16 units), with nothing to say that there was more, while a label comes whole. A value of that length therefore ends with `…` wherever it is shown, `--json` included, and text typed with `--secret` that the cut split is masked up to the `…`; one or two of its characters can still show. `equals`, `type`'s own check and `set` compare what iOS handed over, without the `…`. `teach` keeps such a typed value as a blank with no example. One or two characters of a secret just before the cut, or a number cut while the field shows it in groups, are dropped from the value. A value that is exactly 512 characters long reads with the `…` too. Decisions D802 and D860.

`type --append` reads the field again after the tap that focuses it, since the tap can bring up another field (Safari's closed address bar opens one that holds the whole address, all of it selected), and answers `verified` only when the field then reads what it held followed by what was typed. On a Simulator, with no `--mode`, it sets the two on a native field as one value, so a selection does not matter. On an iPhone or iPad, a web page's field, a view of several lines or with a `--mode`, a field whose tap changed what it holds gets nothing; one that was already selected is typed over, and the reply says `NOT verified` (D959).

Typing into such a field, or past that length, is limited:

- `type --append` into a field whose value ends with that `…` is refused with nothing typed, and so is a secret on a Simulator or `--mode set` with no target there, which would write the whole field from the part that was read. To add to it, tap where the text should go and `type --mode paste` with no target.
- Replacing or clearing it works: a Simulator's own field is emptied in place, and elsewhere the runner selects all and deletes once. With nothing installed on an iPhone or iPad a field is emptied with one backspace per character read, so it is refused: select all it holds, then `type` with no target (D803).
- On a Simulator, text that would take a field past 512 characters is refused before anything is sent, because it goes in short runs that each wait for the field to show the one before. `--mode paste` sends it in one piece without waiting (D859).
- Where more than 512 characters should now be in a field, the reply carries no `verified` and says that what lies past the first 512 is not checked; a difference within the first 512 is still `NOT verified`.
- On Android, Chrome's number fields (`<input type="number">`) list their label as their text, so `type` into one answers `NOT verified` although the page gets the number (as in 0.1.8). Read the page, or `check` the value another way, before typing again.

### Holding the screen to a condition

The SDK `assert_*` calls and `check` or `assert` steps in a batch or replay fail when the screen is not as it should be. They touch nothing. Each assertion is saved by `save` as a step, and `replay` holds the run to it, so a saved run is a test with no model in it.

```ts
await phone.assertText("Order placed");
await phone.assertValue("Total", "€24.99");
```

| Assertion | Holds when | Waits |
|---|---|---|
| `text TEXT` | an element's label or value holds the text | yes |
| `no-text TEXT` | no element does | no: read once after the screen settled |
| `value TARGET EXPECTED` | what `check` reads for the target equals the value | yes |
| `screen TEXT` | a label is the whole text (`A\|B` takes either) | yes |
| `pixels FILE` | the screen matches the saved baseline picture, within `tolerance` percent, in `region x,y,w,h` (default: the screen below the status bar, and on a Simulator above the home indicator) | no |
| `audit` | the audit finds nothing | no |
| `net clean` | no request failed since the last action (on Android, a page in Chrome or a debug web view; on iOS, an app started with `launch <app> --expect net`) | no |
| `net seen TEXT` | a request whose address holds the text was seen since the last action | yes |
| `perf LIMIT...` | the app in front is within every limit (below) | no |
| `storage CHECK...` | the app's stored data passes every check against the session's baseline (below) | no |

On iOS requests are heard only from an app started to be watched (D420). `net clean` and `net seen` with nothing heard and such an app not in front are refused, because silence would say nothing: start it with `launch <app> --expect net`, and a saved run keeps that on its launch step. On Android only a web page's requests are seen, so `net clean` with nothing heard and no web page on the screen is refused too. A release build's web view is on the screen and its requests are not seen, so there it still holds with `0 seen` (D987).

A condition that can come true by itself waits for it: up to 5 s, or `timeoutMs` milliseconds (`0` reads once). A failure says how long it waited. A condition that says nothing is there, or nothing went wrong, is read once after the screen has settled: waiting for it would only hide a late error.

A pixel assertion compares against a kept picture and its metadata file, which records what it was taken on (size, light or dark, the system). A baseline taken on another screen fails and says so: `baseline was 1080x2424 light on Android 17, this device is 1170x2532 dark on iOS 27`, not `3 regions changed`. A part that moves between pictures (a clock, a cursor, a looping animation) is left out. A device that does not say where its status bar ends (a Simulator held sideways, for one) cannot have its whole screen held, because the clock in the bar changes by itself: a `region` below the bar is required there, and the reply says so. Replacing a baseline is refused when `CI` is set unless `PHONEDRIVER_BASELINE_UPDATE=1`, because a run that keeps what it sees as the baseline can never fail. A saved run keeps its baseline beside its steps file or below it; a path that leaves that folder is refused.

`assertPerf` holds the app in front to limits on what `perf` reads: `jank<=P` (percent of the frames that were janky), `slow_ui<=P` (percent in which the app's UI thread ran late), `worst_ms<=N` (the longest frame), `mem_mb<=N` (the memory it holds), `cpu<=P` (the share of one core its processes used, on iOS) and `threads<=N` (an iPhone's or iPad's). The frames are those drawn since the count was last started: run the action with `--expect perf` first, and the numbers are that action's. The check reads the count and leaves it running. A limit it cannot read (no frames on a Simulator or an iPhone, no memory from an app that is not running) refuses the call and says nothing was checked, and `mem_mb` alone works where frames cannot be read. An Android emulator draws on the computer's GPU, so its frame times say little about a phone's.

```ts
await phone.tap("Jank", { expect: ["perf"] });
await phone.assertPerf({ jank: 5, worstMs: 32, memMb: 20 });
```

`assertStorage` compares the app's preferences, databases and files with the baseline the SDK `storage({ begin: true })` call took in this session; without one it refuses and names the baseline call. `clean` holds when nothing changed, `maxAdded` when at most that many preference keys, database rows and files are new, and `noSecrets` when nothing written since the baseline looks like a secret: a new or changed value under a key or column named as one (token, password, secret), a value shaped as one (a JWT, a long random key), or a text this daemon was given as a secret, under any name. Values are never printed, only their length. The contents of files are not read. An app can write by itself a moment after its first start (androidx writes `files/profileInstalled`), which breaks `clean`: take the baseline after that, or use `maxAdded`.

```ts
await phone.storage({ app: "dev.phonedriver.testbed", begin: true });
await phone.tap("Write token");
await phone.assertStorage({ noSecrets: true });
```

`replay <file> --invariant SPEC` holds a condition after every step, and `--invariant` repeats: `text:TEXT`, `no-text:TEXT`, `screen:TEXT`, `audit`, `net-clean`, `perf:LIMIT[,LIMIT]` and `storage:CHECK[,CHECK]`. The first that does not hold stops the replay with exit 6 and names the step and the invariant; no later step runs. With a `perf` invariant each step's action counts its own frames. With a `storage` invariant the replay takes a baseline before the first step, unless the session already has one for the app. Invariants are not steps and are not saved.

```
$ phonedriver replay writes.steps --invariant storage:no-secrets
error: step 2 of 3 (tap "Write token") failed: invariant `storage:no-secrets` broke after it: assert failed: dev.phonedriver.testbed wrote what looks like a secret since the baseline: pref settings auth_token: added •••(58)
```

Decisions D1120 and D1121.

`replay` stops at the first failed assertion (exit 6), and `replay --keep-going` goes on and lists every one that failed. `--json` gives one object each: `{"kind", "expected", "actual", "waited_ms", "step", "ok"}`. Exit 6 is a test that failed; exit 1 and 4 are a run that could not run. The SDK exposes the same checks as `assert_text`, `assert_no_text`, `assert_value`, `assert_screen`, `assert_audit`, `assert_net_clean`, `assert_net_seen`, `assert_perf` and `assert_storage`. Decisions D380 to D384 and D658.

### Filling a form

The SDK `set(fields)` call and a `set` step put the fields of a form in the state their values name, in one call. A field is the text beside it or an `@ref`; keys in a map are field names:

```ts
await phone.set({ Name: "Ada Lovelace", "Dark theme": "on", "Accept terms": "on" });
```

```
ok set 3 fields · 1 already
✓ "Name" Ada Lovelace
= "Dark theme" on
✓ "Accept terms" on
```

`✓` is a field it set and `=` one that already held the value, which it did not touch. Each line is what the screen shows after, read back, so a switch that did not turn says so and the call fails. Running the same `set` again sends no input at all. The fields are done in the order given, and the first one that fails ends the call; the fields before it stay set:

```
error: set stopped at field 3 of 4, "Acept terms": no element matches "Acept terms"
✓ "Name" Ada
✓ "Dark theme" on
not tried: "Email"
hint: Use one of these instead: @e4 checkbox "Accept terms" off
```

A field below the fold is scrolled to as a `tap` scrolls to text, and a text field under the keyboard is reached as `type --into` reaches it. A segmented control is set by the segment's own name, `Pro=on`: SwiftUI gives the control no label, so `Plan=Pro` finds nothing on iOS. The error then says so: `A segmented control has no name of its own, so set its segment: "Pro=on".` Date wheels in a form are read and turned where they are; when the keyboard of a field typed before them covers them, `set` presses return in that field to end its editing (not in a web page, where return can submit the form). Standing orders (the `expect` option with `keep`, or the session's) run between fields as between a batch's steps, so a dialog or permission prompt that a field's tap raised is dismissed before the next field and named on that field's line: `✓ "Notifications" on · dismissed "Not now" (standing orders)` (D178). After a switch or checkbox the `set` turned, the orders keep looking for up to 1 s, because Android's permission prompt comes up about a second after the tap that asks for it: `✓ "Notify me" on · denied "Don’t allow" (standing orders)` (D196). A secret field is passed as `{"field": "Password", "value": "...", "secret": true}` and is set last: the daemon masks it in replies, errors and traces. The per-field results are in `.data.steps[0].fields`.

`save` keeps a `set` as one step, with a field's `{{blank}}` filled by `--var` on `replay` as in any step. A field set as a secret is saved without its text and with a `secret_env` of its own (`PHONEDRIVER_SECRET_1`, `_2`, in order), which `replay` reads from the environment as it does for a typed secret. A `set` replayed on a form that already holds its values is a good replay and sends no input (D149).

| Field | Value | What `set` does |
|---|---|---|
| A text field | any text | types it, replacing what is there, and checks the field shows it |
| A switch or checkbox | `on` or `off` | taps it when its state differs, then reads its state |
| A radio button | `on` | taps it when it is not chosen. `off` on a chosen one is refused: choose another in its group |
| A tab | `on` | taps it when it is not selected, then reads that it is |
| A slider | `50%` or a number | drags to that share of the track, or to that number, reads the number back and corrects; a value within one step of the one asked is set, and the line shows the value it reached |
| A date or time button | `2026-12-18` or `19:45` | sets the picker as `tap --select` does, and reads the button's text |
| A dropdown | the option's text | taps it open, taps that option, and reads what the dropdown shows |

An Android slider shows a percentage whatever its range, so on Android `Volume=50` and `Volume=50%` are the same. A slider that shows a plain number is dragged to both ends first, so a number outside them (`Brightness=70` on a track of 0 to 10) fails with the ends in the message. `50%` of a slider that shows a plain number is dragged there and the line shows the number read. A dropdown option that is not on the open list fails with the options it shows.

`clear` empties a field. A device that cannot set a field's value (an iOS Simulator) clears it by typing an empty text into it, and the reply says `cleared` (decision D519). `open <url>` on a device where no app handles the link fails with `no app on this device opens <url>`, not the system's code (decision D520).

### Dates and times

A field that opens a date or time picker is set in one call: the tap opens the picker, `--select` sets it, reads the value back from the picker and confirms. When the picker is already open, send `--select` to the button that confirms it (`tap "OK" --select 07:30`): the picker is set first and the button is tapped once.

```
$ phonedriver tap "Date" --select 2026-12-18
ok tapped @e8 "Date", set the picker to 2026-12-18, then tapped @e59 "OK" · verified
$ phonedriver tap "Time" --select 19:45
ok tapped @e10 "Time", set the picker to 19:45, then tapped @e644 "OK" · verified
```

A date is `YYYY-MM-DD` and a time is 24-hour `HH:MM`, whatever the picker shows and whatever language it is in. The button that confirms is tapped only after the picker itself shows the value asked for.

| Picker | How it is set |
|---|---|
| A calendar (Android's own, Material Components, Compose Material 3, a web page's date field, iOS's compact date picker) | a month step at a time, then the day; a date more than 36 months away goes through the picker's list of years (Android) or its month and year wheels (iOS) |
| Date or time wheels on Android | the value is typed into each wheel, and the whole value is read again after the last one, because a wheel can move its neighbour |
| Date or time wheels on iOS | each wheel is turned the shorter way round: a tap moves it up to three rows, a drag further, and the wheel is read and corrected until a second read agrees |
| A time picker with a text input mode (Android's own, Material Components, a web page's time field) | switched to it, the digits typed, AM or PM chosen |
| A clock face with no text input (Compose Material 3) | the hour and the minute are tapped on the face; a minute between two marks is dragged to and corrected until the picker reads it |

The names of the months and of AM and PM come from the device, in the language the app is drawn in, so nothing depends on English: German, Japanese and Arabic (with Arabic digits) are run on the emulator and the Simulator. Buttons are found by their ids, or by where they are when they have none.

A picker it cannot set is left open, nothing is confirmed, and the error shows the screen. That happens when the picker is in a calendar that is not the Gregorian one, when it is drawn in a language that is neither the device's nor the app's (nor English, on iOS), when a Compose time picker is in its text input mode in another language than English, and when a clock names neither AM nor PM in the device's words or in English. A picker that is still open after its confirming button was tapped is an error too, with the screen. A button that confirms and has neither a known id nor the text `OK`, `SET` or `Done` is not tapped: the reply says the picker is set and that the button is yours to tap. So is a `Done` or `OK` that the page already had before the tap brought wheels up: Contacts' `Done` saves the whole contact, and its birthday wheels come with no button of their own. Wheels in a window of their own over a form are turned where they are; the form's rows behind them do not count as covering them (D968). iOS wheels take each step as it is made and have no button, so a step that fails leaves them where the error says; when they show something else than at first, the error says what they showed and what they show now (D969).

A date in the month shown takes 3 to 5 s, a month step about a second, a date decades away 11 to 15 s on Android. On the iOS Simulator a date 36 years away takes 6 to 8 s in the calendar and about 7 s on inline wheels, a date a day or a month away on inline wheels 2 to 2.5 s, and a time 1 to 11 hours away 3 to 4 s. `save` keeps the step with its value, so a replay sets the same date wherever the picker opens.

### When something lies over the target

A `tap`, `type --into` or `clear` that names an element does not press what lies over it. Where another element that takes a touch covers the middle of the target, the touch goes to a part of the target that is clear. Where none is, the call fails and sends nothing:

```
$ phonedriver tap "Save"
error: @e12 is under the Upgrade button
hint: Run `phonedriver scroll down` to move the element out from under the Upgrade button. If nothing scrolls, wait for the Upgrade button to close before you tap.
```

Which of two elements is on top comes from Android's drawing order, or on an iOS Simulator from a hit test. A physical iPhone and a web page report neither: there the touch still moves off something that covers part of the target, and something that covers all of it is not told apart from something behind it. A tap at an `x,y` goes exactly there. Decision D951.

### Closing an iOS sheet or popover

An iOS popover, or a sheet that leaves the page showing behind it, is listed with a `dismiss popup` element that covers the screen, the popup included. `tap "dismiss popup"` closes it: the touch goes to the far left edge at 20% of the height, or at 80% when the popup lists something higher up. A sheet that fills the screen is not listed with one: use its own close button. Where the popup leaves no room above or below what it lists, the reply says nothing changed. On an iOS Simulator a tap outside a date picker's popover also reaches what lies under it there. Decision D953.

### When a tap finds nothing

A `tap`, `type`, `scroll` or a `check` step whose target is not on the screen, or whose `@ref` is gone, answers with what the screen shows now, as lines against the screen the agent last saw, so the next call can use a ref from the error itself:

```
$ phonedriver tap "Dark theme"
error: no element matches "Dark theme"
hint: Use the screen below to choose the next target.
screen now, against what you last saw:
app com.google.android.apps.nexuslauncher
@e33 text "Gmail"
…
```

When nothing changed the hint says so and no screen is repeated. A ref the session never saw still answers that refs are per session. Decision D114.

On Android, before a `tap` on text gives that answer, it looks where the screen scrolls. When no label on screen is close to the text, it drags down the list, then along a row of tabs that scrolls sideways (to the right, and back to the left when the row is part of the way along), up to 6 times in all or to the end, and taps the text when it shows:

```
$ phonedriver tap "Shop"
ok scrolled right 3 times, then tapped @e80 "Shop" · new screen
```

When the text does not show, it drags back by as far as the rows moved, so the screen and the refs are the ones from before, and the hint says what it tried:

```
$ phonedriver tap "Zebra crossing"
error: no element matches "Zebra crossing"
hint: The screen scrolled down to the end and back without finding the text.
```

After 6 drags on a longer list the hint names the `scroll --until` that looks further. A feed of cards as tall as the screen cannot be measured, so it stays where the look ended and the hint says `The screen is where that left it.` A toolbar, or a web page's fixed header or foot, stays put and is not counted among the rows, so a page whose own rows have no name stays where the look ended too (D896, D941). A full-screen pager is not dragged, and neither is anything when a label on screen is close to the text (the hint lists those instead) or the tap was sent with `--no-settle`. A step of a `batch`, a `then` path or a replay looks the same way. Decision D140.

On Android with gesture navigation, the edges of the screen belong to the system: a finger that goes down there is Back, Home or the notification shade. The look, `scroll`, and `swipe` without `--from` start and end their drags clear of those areas, as the device reports them; a strip or list too small for a drag outside them is not dragged, and the reply says `Did not drag right: the system's gesture area covers it.` (`scroll` fails with the same reason). A `tap` on an element whose middle lies in one of those areas taps the part of it outside the area; an element the areas cover whole is not tapped. One under the Home or shade areas is answered with the scroll that brings it clear. One in the strip down a side, such as a web checkbox near the left edge, is in it however far you scroll: the reply names the `tap x,y` of its point, and neither a `tap` that looks for it nor `scroll --until` drags on (D976). `tap x,y` and `swipe --from` are never moved. With three-button navigation nothing changes. Decision D264. On an iPhone Simulator held upright, a tap (also the one of `type --into`) on an element whose middle lies under the status bar goes to the part below the bar, and `type --into` a field under the keyboard hides the keyboard first, as `tap` does. `clear` does the same there and on Android. So does either for a field under a bar that stands on the keyboard, such as Safari's form bar or the suggestions on iOS's keys; a field under a bar that stays is refused as `tap` refuses it. A web field that the tap does not give focus is refused, with nothing typed. On Android, `type --into` and `clear` aimed at a line that only shows text, with nothing to tap in or around it, send nothing and name the screen's text fields; aimed at a button whose tap leaves focus on another field, they send nothing and name that field. A web page's label and text read from pixels are tapped as before. Decisions D851, D852, D886 and D977.

### Standing orders

An agent usually knows the interruptions a cold app will bring: Chrome's "Stay signed out" and "No thanks", the notification prompt of a first launch. Left alone, each one ends a `then` chain, a `batch` or a `launch --path` at the interruption and costs a call to read and a call to dismiss. A standing order says once what to do:

```
$ phonedriver launch Chrome --expect 'dismiss:"No thanks"' --expect 'dismiss:"Stay signed out"' --expect alerts:deny
ok launched Chrome · dismissed "Stay signed out", "No thanks" (standing orders) · new screen
```

An order is `dismiss:"<label>"` (tap the control with exactly that label) or `alerts:allow`, `alerts:deny` or `alerts:stop` (answer a system permission alert, or leave it alone, which is the default). `--expect` is repeatable and belongs to one call. The SDK `expect({ set })` call keeps orders for the session, `expect()` lists them, and `expect({ clear: true })` removes them; an action option `expect` with `keep: true` does the same before that action.

An order is tapped only when the screen is an interruption the action did not ask for, and the control is in it:

- a system alert, a dialog window of the app, or, on iOS, a sheet or popover listed with `dismiss popup`. A sheet that fills the screen and a full-screen cover are listed like any page, so no order taps on them except as the first screen of a launch (D954);
- the first screen of a `launch` or `open` that started the app, where a first-run page is the interruption; an app that was already running shows the page it was left on, and nothing on it is tapped (run on Android; the iOS Simulator follows the same rule and was not run live; an iPhone cannot tell yet);
- never when the next step of the batch or path wants that control: the step taps it itself.
- in a `batch` or `then` chain that began with a launch that started the app, at a step that cannot find its target: a first-run page that came up late is dismissed and the step tried again, `dismissed "No thanks" (standing orders), then tapped @e96 "Search Google or type URL"`;

The label must equal the control's exactly (case, curly quotes and look-alike characters aside, never part of a label), and the screen must hold one such control. A label on any other screen is not tapped. There are at most three taps per action: a fourth interruption is left, and the summary ends `orders ran out after 3`. `alerts:allow` and `alerts:deny` answer Android's permission dialogs by the dialog's own buttons and an iOS alert by `Allow`, `Allow While Using App`, `Don't Allow` and the like; an alert that is not a permission request (USB debugging, an app that is not responding) is left to you.

`phonedriver save` writes the orders in force (the session's, and its own `--expect`) onto each step of the file, so `replay` and `launch --path` meet the same interruptions the same way; a replay may also be given `--expect`. The dismissals themselves are not steps. Decision D152.

Every tap an order makes is in the summary line, marked `(standing orders)`, and with `--json` in `dismissed`. A tap on a system alert counts only once that alert has closed: one that is still up is tapped again, and after three taps the summary says it is still up and claims nothing for it (D970). Decisions D150 and D151.

### The request behind a tap

On a page whose requests phonedriver can see, a reply names the request that explains what the action did:

```
$ phonedriver tap "Place order"
ok tapped "Place order" · no change after 512ms
net POST /api/checkout 422 in 310 ms
await phone.wait("request:/api/orders");
ok GET /api/orders 200 in 96 ms
```

After each action the reply gains a `net` line for each request that began during it and failed (status 400 or over, or no response), then for each one still running when the screen settled (`net POST /api/checkout still running after 2.1 s`): three at most, then `net +2 more failed`. A tap whose requests all answered gains nothing. `--expect net` (or the SDK `expect({ set: ["net"] })` call for the session) names every request, the slowest first. A line is the method, the path, the status and the time to the response. It never holds a header, a body or a query value (`/search?q=…`), shows the host only when it is not the page's, and masks a secret you typed in the session wherever it is in the path. `wait request:<text>` ends when a request whose path holds the text has answered, counting one that answered since your last action. Decisions D214 to D216.

`phone.logs({ net: true })` lists the requests seen since the session's first command on the device, newest last, the last 40 (`head: 0` for all); `failed: true` keeps the failed ones. The daemon `logs` method's `paths: true` option shows request paths even after a password or code field was on screen. What a person typed there may be in them, and it cannot be masked.

```
POST /api/address 422 in 11 ms
GET /api/feed 500 in 7 ms
GET /api/ping still running after 41.2 s
```

Which requests are seen: on Android, those of a web view in an app that is a debug build (or that turned web debugging on), read from the same debugging socket as the page reader (D217), and those of a page in Chrome, read the same way (run on the API 37 emulator: a link tapped in Chrome showed `net GET /help/example-domains still running after 458 ms`, and `logs` with `net` listed the page's four requests with their statuses). They are followed from the first screen read that shows the web view, so a request sent in the first moments after a page first appears may be missed. A native screen, a release build's web view, and an app's own requests outside its web view are not seen, and nothing is printed for them. On the iOS Simulator, an app started with `launch <app> --expect net` (or under `expect net`) is watched through CFNetwork's own log (D420): `ok launched Testbed, watching its requests`, and an app that was already running is restarted (`restarted Testbed to watch its requests`). Each reply then carries the same lines, with the app's host always shown (`net POST 127.0.0.1:62113/api/address 422 in 5 ms`). An https request is named by method, host, status and time, and its path is shown as `/…` because Apple hides it (`net GET api.shop.example/… 422 in 310 ms`); a cleartext request shows its path. A redirected request shows its last address and the last hop's status and time. Not seen: a page in Safari or a web view, an app with its own socket stack (Flutter's `dart:io`), requests before the launch. Run on an iOS 26.5 Simulator. On an iPhone or iPad connected by the cable, `launch <app> --expect net` reads the app's own packets (D424): the app starts without a restart, and cleartext requests read like the Simulator's (`net GET 192.0.2.10:18931/api/orders 200 in 40 ms`); an https request shows `net TLS api.shop.example/… encrypted: status not visible, 4.8 kB in 320 ms`, since its status is encrypted; a connection that did not become a request says how it ended (`refused in 3 ms`, `timed out after 10.0 s`, `abandoned by the app after 4.0 s, no answer`). Packets of other apps are dropped on arrival and never stored. Several requests on one open connection each show (the app's records of 36 bytes or more after a quiet second). Run on the test iPhone (iOS 27.0.1, cable, a server on the Wi-Fi): cleartext 200, 404 and 422 lines 20 of 20 per case, and 150 of 150 for the 422 (the phone hands its packets over up to a second late, so a reply may wait up to 1.2 s for a connection whose request has not been read), a 3 s request `still running` and then `200 in 3.0 s`, an unanswered request `abandoned by the app after 4.0 s, no answer`, https 20 of 20, 0 lines about other apps. Not seen on a phone: https paths and statuses, HTTP/3 over QUIC (a host that offers it shows nothing), Safari and web view pages, other UDP, connections opened before the launch. Over Wi-Fi or the tunnel Apple closes the packet service, and `launch` with `--expect net` is refused with that reason. `wait` with `request` and `logs` with `net` on a Simulator with nothing seen say to launch the app with `net`. `phonedriver doctor` says the same on each Android device's `requests` line.

### What an action cost the app (Android; memory only on iOS)

`--expect perf` (or the SDK `expect({ set: ["perf"] })` call for the session) reads the app's frames and memory before an action and after it. The reply always carries the numbers as `perf`; the CLI prints a line under the summary only when the action was notable:

```
$ phonedriver tap "Jank" --expect perf
ok tapped "Jank" · new screen
perf 25 frames, 24 janky, 22 slow ui, worst 650 ms, memory 195 to 195 MB (+0)
$ phonedriver perf
perf 123 actions measured, 23 notable
  step 1 tapped @e33 "Jank": 25 frames, 24 janky, 22 slow ui, worst 650 ms, memory 195 to 195 MB (+0)
```

The line counts the frames the app drew during the action (`dumpsys gfxinfo`), the janky ones, the ones in which the app's own UI thread ran late (`slow ui`), the slowest frame (a bucket of gfxinfo's histogram, so a few milliseconds coarse), and the app's resident memory before and after, in megabytes. A `launch` measures the app it launches, and the line names the app in brackets when it is not the one the session measured last. `--json` gives `perf` with `frames`, `janky`, `slow_ui`, `worst_ms`, `mem_before_mb`, `mem_after_mb`, `stall_ms` (the longest a frame waited, after it was due, for the app's UI thread to begin it; absent where Android lists no frames; D662), `emulator`, `judged`, `notable` and `line`; a program reads them with `phonedriver_core::perf::Sample::from_reply(&reply)`, which is `None` when the reply has no `perf`. Nothing is read when the order is not given.

An action is notable when its memory grew by 20 MB, or when the app's UI thread ran late in enough of its frames: on an emulator at least 8 frames and at least 75 % of the frames drawn, on a phone at least 13 frames and 20 %. An emulator's software renderer makes frame times meaningless (a smooth tap read 40 to 120 ms frames, nearly all janky), so on both only the app's own thread and its memory count. The phone's figures were counted on one Android 13 phone at 90 Hz; a hitch of fewer frames passes without a line. Memory is the resident set, which includes pages shared with other apps; read its change, not its level. The window is from the action to its settle, so an animation longer than the settle is cut. A `replay` step is not measured. Decisions D445 to D448, D604.

On an iOS Simulator, an iPhone or an iPad the order reads the app's memory and no frame times, and the line and the session summary say so. An action is notable there when the memory grew by 20 MB:

```
$ phonedriver tap "Grow" --expect perf
ok tapped @e2 "Grow"
perf memory 258 to 282 MB (+24), frame times not read
```

`perf` in `--json` then has `frames_unread` with the reason and no `frames`, `janky`, `slow_ui` or `worst_ms`: they were not zero, they were not read. A Simulator's memory is the resident size of the processes inside the app's bundle, from this Mac's process list. An iPhone's or iPad's is their physical footprint, from the device's instruments service, over the cable or, off a Mac, over the remote pairing's tunnel; a Mac does not read it over Wi-Fi. On the test iPhone the two reads added about 2 to 3 s to an action. Decisions D719, D720.

The read after the action also gives the share of one CPU core the app's processes used (`cpu_percent`). On an iPhone or iPad it also gives their threads (`threads`) and the frames per second the whole screen drew (`screen_fps`), and the line adds `cpu 37%, 21 threads, screen 59 fps`. On a Simulator the CPU share is `ps`'s `%cpu`, an average that decays over the last minute, and no thread count is read. The screen's rate is the device's, from its graphics service, not the app's own frames, so the frame counts stay unread. A device that sends no graphics sample within 2 s gives no rate. These add about 2.5 s to the read after an action on a device, and were proven against recorded message shapes, not on an iPhone. Decision D1150.

### What an app costs the battery (Android; CPU time only on iOS)

The SDK `drain({ app, begin, idleS })` call reads what an app costs the battery:

```ts
await phone.drain({ app: "com.example", idleS: 6 });
await phone.drain({ app: "com.example", begin: true });
await phone.drain({ app: "com.example" });
```

```
drain com.example over 7 s in the background: wake lock "jobs:drain" held for 6 s, power estimate needs a phone
drain com.example baseline kept (uid 10234, 1 wake locks held now)
drain com.example over 9 s since the baseline: wake lock "jobs:drain" held for 8 s, power estimate needs a phone
```

With no baseline, `drain` sends the app home, waits `idleS` seconds (60 by default, at most 600) and brings it back, then reports what the app held and used in that time. With `begin: true` it keeps the counters now and the next `drain` reports the difference. A `drain` whose client goes away while it waits ends there and brings the app back (D628). It names the wake locks the app's user id holds (`dumpsys power`), says how long each was held within the window, gives the app's CPU time (`dumpsys batterystats --checkin`, when the device counted any) and, on a phone, the device's own power estimate in mAh and mAh a minute. The battery statistics are not reset. An emulator has no battery: wake locks and CPU time are real, the power estimate is left out and the line says so. A phone counts CPU time and power only while it runs on its battery: when it charged for the whole window, as one on a USB cable does, the line gives the wake locks and says `cpu and power are not counted while the phone charges`. The mAh figure is the device's estimate, not a measurement, and none has been counted on a phone off its charger. Decisions D449 to D451.

On iOS, `drain` gives the CPU time the app's processes used in the window and what their memory grew by. On an iPhone or iPad it also gives the bytes they read from and wrote to storage (`data.memory_growth_kb`, `disk_read`, `disk_written`). On every platform the reply adds `cpu_percent`, the CPU time over the window's length. No wake lock and no power figure is read, and the line says so. The instruments' energy gauge gives a level at the moment it is read, not what was used between two reads (D1151):

```
drain dev.phonedriver.testbed over 10 s in the background: cpu 4.1 s, no power figure per app is read on iOS, iOS has no wake locks to read
```

iOS counts by process: when the app stopped or started again in the window, the line says that its CPU time is not known. `begin: true` names the app's process, or `not running now`. Decision D721.

### What an app changed on disk (Android, iOS Simulator)

The SDK `storage({ app, begin })` call reads what changed in an app's storage:

```ts
await phone.storage({ app: "com.example", begin: true });
await phone.storage({ app: "com.example" });
```

```
storage com.example baseline kept: 0 preference entries, 1 files, 0 tables
storage com.example 3 changes since the baseline
pref settings dark_mode: true -> false
row databases/orders.db/orders: 9 -> 10 rows, added 10|tea|19
file files/receipt-20.txt: added (7 B)
```

`begin: true` keeps the app's data as it is now, in the daemon's memory only; nothing is copied to this computer. The next `storage` prints the preference entries, SQLite tables (row counts, with the added, removed or changed rows of a table of 50 rows or fewer, one line a table) and files that changed since. It reads the app's own folder as the app's user (`run-as` for a debuggable app, root where the device gives it). A device with no `sqlite3` shows a database's file size only and says so. A non-debuggable app on a phone is refused, with what would be needed. A value is shown as `•••(n)` with its length when its key names a secret (token, password, secret, auth, pin, otp, cookie, session and the like) or when its shape is one (a JWT, `sk-`, `ghp_`, `AKIA` and similar prefixes, long hex or base64); a table cell is judged by its shape alone, since the column name is not read. Text typed with `secret` is masked by the daemon's own secret list besides. A cache folder is left out. Decisions D452 to D455.

On an iOS Simulator `storage` reads the app's data folder, which is a folder of this Mac: preferences, SQLite tables (with the Mac's `sqlite3`) and files, with the same lines and the same masking. Preferences are asked of the Simulator (`defaults export`), because a value the app has just written reaches its plist file some seconds later. `Library/Caches`, `tmp` and `SystemData` are left out. An iPhone's app data is not read. Decisions D597 to D600.

### The app's links and what a crash looks like (Android, iOS Simulator)

The SDK `routes({ app, fuzz })` call lists an app's links and entry points, and with `fuzz: true` sends odd inputs to find crashes:

```ts
await phone.routes({ app: "com.example" });
await phone.routes({ app: "com.example", fuzz: true });
```

```
routes com.example: 3 links, 2 entry points
link com.example://list/*  .MainActivity
link com.example://tab/*  .MainActivity
link com.example://product/*  .MainActivity
entry activity com.example/.MainActivity answers android.intent.action.MAIN
routes com.example fuzzed 3 links with 54 inputs in 168 s: 2 crashes
crash com.example://product/: java.lang.IndexOutOfBoundsException at com.example.MainActivity.product(MainActivity.java:121)
crash com.example://product/9223372036854775808: java.lang.NumberFormatException: For input string: "9223372036854775808" at com.example.MainActivity.product(MainActivity.java:121) (+9 more inputs, same exception)
```

`routes` lists what `dumpsys package` says the app answers: each link as an address `open` takes (`*` where any path fits) with the activity that answers it, and the exported components that answer an intent filter. A component with no intent filter is not listed. `fuzz: true` sends each link, one at a time, a fixed list of awkward inputs: an empty segment, `0`, `-1`, the integer limits, text, 2000 characters, unicode, a NUL, a bad percent escape, `../`, quotes, a space, `null`, and the link with an empty query, one key, empty values and a repeated key. After each input it waits 2.5 s, reads the crash buffer from that input on and whether the process is alive, and when the app crashed, stops it and starts it again before the next input. One line per crash: the link and first input, the exception's first line and the code that threw it, and how many more inputs of the same link threw the same exception. It sends at most 300 inputs, at about 3.3 s each, so a run is bounded by about 17 minutes (the testbed's 54 inputs take about 3 minutes). A crash that comes later than 2.5 s after its input would be named on the next one. Interrupting the call (Ctrl-C, or a client that goes away) stops it before the next input (D628). It sends links only, no taps, so a screen that needs a state first is not reached. Decisions D456 to D464.

On an iOS Simulator `routes` lists the URL schemes of the app's Info.plist, each as `scheme://*`, and no entry points; universal links are not read. `fuzz: true` puts each input where the host goes. An address the Simulator cannot parse is skipped and counted (`1 more this device cannot send`). A crash is a process that ended; its exception and frame come from the report macOS writes about 24 s later, which the fuzzer waits up to 40 s for. macOS writes no more than 25 reports for one app: past that the crash is reported with no name until old reports are removed from `~/Library/Logs/DiagnosticReports`. An iPhone's routes are not read. Decisions D595, D596 and D600 to D603.

### The code behind an element

The SDK `where(target)` call gives the file and line of the app's code that made one element. It works on a Flutter or React Native debug build and on an Android app's own layout views:

```ts
await phone.where("#b1");
```

```
lib/main.dart:118:11  ElevatedButton (label at :121)
```

The line is the widget the app's own code made: under a `Semantics(identifier:)`, the first widget below it; otherwise the `Text` with exactly the element's text. When the same text was made in two places, no line is shown and `where` says how many. A path is relative to the `cwd` given to the SDK when the file is under it, otherwise to the app's package (`lib/main.dart`); a widget from a package in the Pub cache is never shown. An element with no id and no text widget of its own (a slider, a tab label given as a string) has no line. Decisions D332 to D335, D343 and D344.

The line comes from the app's widget inspector, through adb to the Dart VM service the app's log names; nothing listens on your machine. A read takes about 110 ms on the API 37 emulator and gives up after 5 s. The app must have started since its log was last cleared.

**React Native.** Start Metro on the machine you run phonedriver on (`npx react-native start`) and run a dev build of the app that loads its script from it (`npx react-native run-android` does both the build and `adb reverse tcp:8081 tcp:8081`). On an emulator whose `10.0.2.2` does not reach Metro, run that `adb reverse` yourself and set the app's debug server host to `localhost:8081` in its dev menu's Settings. Then ask:

```ts
await phone.where("#b4");
```

```
testbeds/react-native/App.tsx:141:7  Pressable (label at :147)
```

The line is the one that wrote the tag. An element with a `testID` gets the line of the tag that carries it, where the person wrote the id; any other element gets the `Text` with exactly its text, or, when the same text was written in two places, the one whose measured bounds are where the element is. An element with neither (a `ScrollView` with no id) has no line. The read goes through React's DevTools hook in the app and Metro's `/symbolicate`, both on loopback; phonedriver opens no port. After a Fast Refresh the lines are those of the changed file as it is now. A read takes about 45 ms more than a snapshot read on a short screen and about 165 ms more on a list of 35 elements, and gives up after 5 s. Seen on React Native 0.88.1 (React 19, Hermes).

Other apps answer in one line, and the call fails with that line, adding the id to search the project for when the element has one:

- **Flutter profile and release builds** have no widget inspector: `… as in a profile or release build. A debug build gives them (\`flutter run --debug\`)`. A profile build was seen on the emulator; a release build was not run.
- **React Native bundled and release builds**, or a dev build with no Metro: `… it is a React Native app, and no Metro answers on this machine at port 8081. A dev build gets its script from Metro (\`npx react-native start\`, then \`adb reverse tcp:8081 tcp:8081\`)`, or `… Metro at port 8081 lists no debugger target for it, as for a bundled or release build`.
- **An Android app with no layout view to find and no Flutter service**, a Compose-only app among them: `… it is not a Flutter debug build (its log names no Dart VM service) and its package has no layout file with a view to find; Compose source lines are not in this release …`; `where` adds `; search the project for its id \`compose_switch\``.
- **iOS** gives no lines yet.

**Android views.** An app's own Android views give lines too, without a Flutter or React Native build:

```ts
await phone.where("#sv_share");
```

```
testbeds/android/app/src/main/res/layout/sight_views.xml:99  ImageButton
```

A view is placed at the line of its tag in the layout file, read from the compiled XML inside the app's APK (every element keeps its source line there), by its `android:id` or, when the element or the view has no id, by its text. The APK is read over adb once and kept until it changes; nothing runs on the device and nothing needs a debug build. An id that two layouts declare is told apart by the element's text, else `where` says `made in 2 places`; layouts the support libraries name (`abc_`, `design_`, `m3_`, `mtrl_`, `material_`, `notification_` and others) are left out. A view the code makes with `new Button(context)` has no layout line and gets none. Run the SDK with `cwd` set to your project folder to get paths from there and the line where each tag begins; a layout found nowhere under it is a library's and is left out. Elsewhere the path is the one inside the APK and the line is the tag's last.

**Compose.** Not in 0.2.0: Compose source lines are not read, because on screens that move by themselves (a pager, a list that jumps to an item, texts moved by an offset every frame) a re-check found wrong lines that nothing flagged, so `where` gives a Compose app its layout lines only and says `Compose source lines are not in this release`. The Compose source reader is not shipped in this release (D908, D910, D1430).

### Why a tap changed nothing

A tap that changed no line of the screen says why when the device shows it, on the summary line, in place of `no change after` or `no element changed`:

```
$ phonedriver tap 180,230
ok tapped at 180,230 · no change: @e9 there is disabled
$ phonedriver tap 180,330
ok tapped at 180,330 · no change: covered by @e11 "Cookie notice", which took the tap
$ phonedriver tap @e1
ok tapped @e1 "Hide Navigation Drawer" · no change: covered by a panel that holds @e10 "Google Photos", which took the tap
hint: Run `phonedriver snapshot` to see the panel's controls. Tap a control in the panel, or run `phonedriver press back` to try closing it.
$ phonedriver tap @e5
ok tapped @e5 "Total: 3" · no change: @e5 is text and takes no tap
$ phonedriver tap "Canvas"
ok tapped @e14 "Canvas" · no text change, pixels changed in @e14 (3,136 pt²)
hint: Run `phonedriver snapshot` to see the screen before you tap again.
$ phonedriver tap "Dead"
ok tapped @e8 "Dead" · no change: the app drew the press and did nothing more
```

Each reason is one fact: the element says it is disabled; a tappable element drawn in front of it holds the tap's point (Android's drawing order; an overlay that takes no taps lets the tap through and is not named, but a panel that holds the target whole and something tappable, such as an open navigation drawer, is, D1195); the pixels inside the element differ from before the tap and nothing else on the screen moved, which is a receipt that a canvas, a map or a toggle drawn without text took the tap; the element drew its press and went back, with nothing else moved; the system says the app is not responding. When none can be shown, the reply and its hint are the ones from before. A tap on a disabled element by its label or ref is still refused before it is sent. With `--json` the reason is `nochange`. All five ran on the Android emulator; on iOS only the press was seen, on a Simulator, and `covered` is never said, since iOS gives no drawing order. Decisions D222 and D223.

In a `batch`, and in a `tap`, `type` or `set` action with `then`, the reason stands after the step's own line: `2. tapped at 180,230 · no change: @e8 there is disabled` (D1188).

A tap whose frames moved while no line of the element list changed answers `no element changed` with a hint, because the tree cannot tell the two causes apart (D1189):

```
$ phonedriver tap "Create account"
ok tapped @e47 "Create account" · no element changed
hint: The screen drew a change, but no listed element changed. The app may have ignored the tap, or it may show the new state without changing an element line. Run `phonedriver snapshot` to check the screen before you tap again.
```

A tap that drew only its press, or nothing at all on a button or other control, does not answer at once: a sheet can come a moment later, so it watches the screen about 1.3 s from the tap in all (1 s after a press that went quiet), and a change in that time is in the reply. A sheet that arrives in that time is read once the tree has held still for 400 ms, though one that pauses longer than that while it rises can still be listed with its title and no button (proven on a fake only); past 1.5 s the reply says `still animating` (D361). A change drawn only inside the control, with no element changed, is its press however late its frames come, and the reply says `no change` with `pressed` (D296). `no change after N ms` then counts the time watched. A tap on blank space answers after 0.5 s. This holds on a Simulator (D246, D258) and on the Android emulator (D296); a sheet that comes later than that is not in the reply.

On a Simulator a tap is also checked against its screen buffer, which phonedriver reads as it is drawn. The reply to a tap that puts up a sheet or an alert on a Simulator comes 400 ms later than the settle, since the next tap, sent at once, was lost while it was being presented (D355). A reply that shows a new screen (`new screen`) is believed from the tree whatever the frames drew, since a Simulator's buffer did not always draw an alert's box and a cold machine's frames come late (D358, D516); so is a difference that lists the tapped control itself as changed or gone, such as a page pushed while the app was stalled (D530). A tap made inside a sheet that redraws 40% of the screen or more (its `Done`) is answered 1.5 s after the tap, because the Simulator's tree keeps the sheet for up to a second after it has gone (D525). A tap after which nothing was drawn never claims the change that came before it: `ok tapped at 100,300 · nothing changed after the tap; the screen had changed before it`, then that screen. When three taps in a row on different elements drew nothing, the reply ends `hint: None of the last 3 taps changed the screen. The Simulator may not deliver touches. Run \`phonedriver doctor --device sim:<udid>\` to check`, which names the Simulator because a plain `doctor` leaves alone a device a live session holds. With `--json` it is `untouched: {taps, device}`. Decisions D246 and D249. When the app changed its tree with nothing drawn before or after the tap, the reply says `nothing was drawn after the tap; the changes below drew nothing` and lists the change; when the screen was drawing a large change in the quarter second before the tap began, a reply that shows a change ends its first line with `the screen was already changing when the tap began` (`moving` in `--json`), since that change may not be the tap's (D260).

### Screens that keep moving

A video that autoplays, a carousel that rotates, a shimmer and a looping banner never go quiet, and an action on such a screen used to wait its 5 s and answer `not settled`. phonedriver now notes what was already moving by itself when the action began (a stretch of the screen of 4,096 pt² or more that changed again and again for 400 ms) and waits for everything else:

```
$ phonedriver tap "Beside"
ok tapped @e7 "Beside" · animating: the 411x256 region at 0,142
- @e10 @e11 @e12 @e13
+ @e7 button "Beside 1"
+ @e8 button
```

`animating: the 411x256 region at 0,142` says that a stretch of the screen at that place was moving by itself and the settle did not wait for it; the testbed's looping stripes took 5.2 s to settle before and 0.58 s now. When an element holds the region, the reply names it (`animating: @e12`). A tap on the moving part itself is read whole around the finger, so it reports a change even when nothing on the tree moved:

```
$ phonedriver tap 40,190
ok tapped at 40,190 · no element changed · animating: the 411x256 region at 0,142
```

A change in the tree always counts, so a tap that changes a line of the screen says so wherever it is. What it cannot see is a change that stays inside the moving part, is not under the finger and changes no line (a carousel's slide replacing the one before while it was already sliding); a tap that changed nothing else then says `no change` with a hint that a change inside what moves is not watched. A new window (a dialog, a menu, the keyboard, another page) lifts the mask, and a burst of change that is not the pattern (a shimmer resolving to content) counts. `wait` for `settled` does not use it, so `wait` for `settled` on a playing video still says the screen is not still. A device that is polled for its picture while idle (a physical iPhone on the runner, and a Simulator whose screen simio cannot follow) shows no pattern, and its actions wait as before. Decisions D153 to D155.

### Saving and replaying a run

`phonedriver save run.steps` writes what the session has done so far to a file, and `phonedriver replay run.steps` does it again with no model:

```
$ phonedriver save run.steps
saved 7 steps to run.steps
1. launch Settings
2. tap "Network & internet"
...
the file holds one step a line: delete the line of a step that was a detour
$ phonedriver replay run.steps
replayed 7 steps in 18.1 s
1. restarted Settings
2. tapped @e4 "Network & internet"
...
screen now:
...
```

Only calls that worked are saved: actions, waits, shell commands, app installs and permission changes, and settings written by key. A `scroll --until` that failed after moving the list is saved as the plain scrolls that moved it, since the step after it may need the list there. An element is saved by an id the app gave it when no other element on the screen has that id, with the text you aimed by beside it, else by its text and role, never by its `@ref`, so the file works in a later session and after the app's words change (another language, new copy; decision D244). Where no text singles the element out it is saved by position, and `save` says how many such steps there are. `save` lists every step it wrote, so a step that was a wrong turn can be seen and its line deleted from the file. After `save` the session's list starts again empty, so save once before a flow (to a file you throw away) and once after it. A text field the keyboard pushed off the screen is saved by its label. `save` also names each typed value that no later step reads back: to check what the app kept, not only what the field showed, end the file with a `check` step of its label with `equals`, or a `wait` step for it, on a screen that shows it. A phone number matches however the app formats it (`wait "0655555552"` finds `065-555-5552`, not `+1 065-555-5552`).

`save` keeps the build of each app a step launches (`"build": "4.37.1 (437001)"`), and a replay whose app is now another build stops before its first step and names both; `--any-build` runs it anyway (D109). A physical iPhone reports no build, so its replays are not checked. The app is found as `launch` finds it, by name or id, and its build is read by id. A replay runs on one device: it asks which once, before its first step, and names it on every step (D123). Each action step also keeps the app it was done in and whether a dialog was in front (`"on": {"app": "com.android.contacts", "over": false}`), and a replay stops before touching anything when the app in front is another or a dialog is in front where there was none, or none where there was one (D110).

A replay stops at the first step that fails, that changes nothing where its saved reply listed a change (a new screen, or an element added, changed or gone), that typed text its field does not confirm (a field that shows `+10655555552` for `0655555552`, or nothing on screen to read), or that is a `shell` command with an exit status other than the step expects. A crash that the step's reply named is printed with that failure, and a tap sent again to a Simulator that dropped it keeps it (D861). A saved `type --submit` is replayed as the typing, then `press enter` once the field shows the text, so a wrong value is never submitted. The first line says how many typed texts were verified (`--json`: `verified`). It prints the steps that ran, the screen, and the step to go on from:

```
error: step 3 of 7 (tap "Intranet") failed: no element matches "Intranet"
1. restarted Settings
2. tapped @e4 "Network & internet"
screen now:
...
hint: Do step 3 yourself. Then run `phonedriver replay run.steps --from 4` for the remaining 4 steps.
$ phonedriver tap "Internet"
$ phonedriver replay run.steps --from 4
```

#### Named paths of an app

A run saved as `paths/<app id>/<name>.steps`, in the folder you run phonedriver in (for the SDK, the `cwd` given to `connect`), is a path of that app: a way to a screen that an agent takes in one call. The app id is the one the screen's `app` line shows.

```
$ phonedriver save paths/com.android.settings/internet.steps
saved 4 steps to paths/com.android.settings/internet.steps
1. launch Settings
2. tap "Network & internet"
3. tap "Internet"
4. wait "Internet"
the file holds one step a line: delete the line of a step that was a detour
it is a path: the last step waits for "Internet", the screen this run ended on, and `launch` names the path. Edit that line if another text tells the screen better.
$ phonedriver replay paths/com.android.settings/internet.steps
arrived at "Internet" · 4 steps in 8.5 s
app com.android.settings (Settings)
@e77 group scrollable↑
  @e78 group "Internet"
...
$ phonedriver launch Settings
ok launched Settings · new screen
...
paths: internet → "Internet" · launch with path <name> arrives on exactly that screen in one call
$ phonedriver launch Settings --path internet
arrived at "Internet" · 4 steps in 10.4 s
app com.android.settings (Settings)
...
```

`launch <app> --path <name>` is the way an agent takes a path: it finds the app as any launch does, goes down the file, and answers with the screen it arrived on. `--var name=value` fills a blank. The name is the file's, or the screen the path arrives on while one path of the app arrives there. A name the app has no path for opens nothing and lists the ones it has. The SDK `launch` verb with `path` (and `vars`) takes the same.

The last line of the file is the landmark, what must be on the screen on arrival:

```
{"landmark":true,"method":"wait","params":{"condition":{"appears":{"role":"other","text":"Internet"}},"timeout_ms":5000}}
```

`save` takes it from the screen the run ended on: the first heading, else the first label that is not a control, and never what a field holds. A label the screen before the last action did not show comes first, so the landmark is evidence that the last step worked, not a tab bar every screen has. When the screen shows nothing new, `save` keeps the label it found and says so (`lands on "Taps", which the screen before the last step showed too`), and a replay that finds it says `ended on "Taps"`, not `arrived at` (D263). It is a guess at the screen's title, so read it once. Change `text` to the label that tells the screen apart (a whole label; `A|B` is either), drop `role` to accept any kind of element (`other` is what a screen read prints as `group`), and raise `timeout_ms` for a page that loads slowly. A path that ends anywhere else fails with the step, the steps that ran and the screen, and taps nothing after:

```
error: the path did not arrive at "Internet": step 3 of 3 (wait "Internet") failed: the screen holds it only inside "Network & internet"
1. restarted Settings
2. tapped @e4 "Network & internet"
screen now:
...
hint: Steps before step 3 ran, and no tap was sent after step 3. If the app changed, save the path again, or edit the last line of paths/com.android.settings/internet.steps to match the current screen. It is the last step.
```

A path is a steps file in every other way: blanks (`{{query:pizza}}`, shown by `launch` as `search(query)`), secrets as environment variables, the build check, the screen check before each step, `--from`. To see an app's paths, list the folder; to remove one, delete its file. Delete the landmark line and the file is a plain run again. `save` refuses a folder named after an app the run was never in, and a screen with no text to tell it by. Decision D118.

A `shell` step expects exit 0, and a command that runs past its time limit fails the step. `save` keeps `"expect_exit": 3` in the step of a command that exited 3 when it was saved, so a replay of the same run passes; add `"expect_exit": 1` by hand to a step that checks for a failure, or `"expect_exit": null` to a step that is only run for its effect and whose exit status does not matter. A step is saved as the command itself.

Text typed with `--secret` is never in the file. `save` writes the step with the name of an environment variable instead, numbered in order, and says which to set:

```
$ phonedriver save login.steps
saved 3 steps to login.steps
1. tap "Sign in"
2. type secret $PHONEDRIVER_SECRET_1 into "Password"
3. tap "Continue"
the secret text is not in the file: set PHONEDRIVER_SECRET_1 before replaying (rename a variable in the file if you like)
$ PHONEDRIVER_SECRET_1=hunter2-test phonedriver replay login.steps
```

The line in the file is `{"method":"act","params":{"action":{"kind":"type","secret":true,"secret_env":"PHONEDRIVER_SECRET_1","into":{...}}}}`. `replay` reads the variable from the environment of the process that runs it (the `phonedriver` command, or the SDK or other client process that runs `replay`), and types it as a secret: masked in replies and traces, never in an error, a log or a file (D70). The name may be changed in the file, but it must begin `PHONEDRIVER_SECRET_`, so an edited file cannot make a replay type another variable of the process. The daemon types a replayed secret only into a field it sees as a password or one-time code field, and refuses the step before typing otherwise; `PHONEDRIVER_REPLAY_SECRET_ANY_FIELD=1` where the replay runs allows any field (D105). When the variable is not set (or is empty) the replay stops at that step as before, and the hint names it. A file saved by an earlier version, whose secret step has no variable, still stops there for you to type it. Other typed text is in the file. A step that held a secret anywhere else, such as in the address of `open` or in a `shell` command, is saved as a manual step that says so, and `replay` stops there (D749).

`apps install <file>` takes a path from the folder you run it in (for the SDK, the `cwd` given to `connect`). A saved run keeps the path as you wrote it, and a replay reads it from the folder the replay runs in, so a run committed beside its build installs from any checkout. A path saved right after `apps install` starts with that install. On a screen with no heading, check the landmark `save` chose (the last line of the file): it may be a tab or a button that every screen has.

#### A control that was renamed: `replay --heal`

A tap, a `clear` or a `type --into` is saved with where its control sat: its kind, its place among the controls beside it, the labels either side and the labels of all of them. On Android, a control the app itself named (`com.example:id/b7`) is saved with that name, its own label and the app it was on. When a replay cannot find the label or id a step names, `--heal` looks for the one control of that kind in that place, makes it the step's target, and says why in the step's line:

```
$ phonedriver replay run.steps --heal
replayed 3 steps in 4.1 s, 1 step healed; `replay run.steps --heal --write` saves them there
2. tapped @e34 "Seven" · healed: "b7" is gone; the button now called "Seven" (id q7) sits between "b6" and "b8", where it was
```

It writes nothing to the file unless `--write` is given, and then only once every step of the run has passed. It refuses, and the step fails with the reason, when: the name is on the screen as a control of another kind (`a switch where it was a button`); more than one control answers to the name, or more than one of its kind fits the place; no control of its kind sits there; the control in the place is one the saved screen had elsewhere (another control that moved, not the one renamed). A step saved before `--heal` has no place to go by and is not healed, and neither is a step whose target is filled from a `{{blank}}`: what fills it is what the run was told to tap, so a value that is not on the screen fails the step and `--write` leaves the blank as it was (D665). It runs on Android and on the iOS Simulator; on a physical iPhone or iPad, where it has not been tried, it is refused with that reason.

When a release renames a control and moves it within its row, so that something else of its kind sits where it sat, `--heal` asks the name the app gave the control. That is Android only, and it is asked only after the place rule has refused. It needs the same app in front, a screen read whole, exactly one control carrying the saved name, that control of the saved kind, and a row that reads as it read: the saved row's labels without this control's own, as a multiset, equal to the labels beside it now, with at least one of them there. The step then runs on that control as it usually does, and its line says why: `"b7" is gone; the button now called "Seven" (id b7) carries the id the step saved, and the rest of its row reads as it read`. It refuses, with a reason of its own, when two controls carry the name, the screen is another app's, the kind changed, the control is now labelled with a name the saved screen had elsewhere, its row no longer reads as it read. A step saved before these three keys were kept has no name to go by, so it is healed by its place exactly as before; so is a control with no label of its own, and one in a row of more than 60 controls, which keeps no labels. `--write` writes a step found this way like any other healed step, and still only once every step of the run has passed. Decisions D385, D386, D388, D390 and D1330.

#### Variables in a saved run

`{{name}}` in a step's text (what is typed, an `open` URL, a `shell` command, a target's text) is filled in when the file is replayed. `save` never writes one; edit them into the file:

```
$ phonedriver replay signup.steps --var plan=pro
replayed 6 steps in 14.2 s (run 3fa91c07)
1. typed into @e4
```

`--var name=value` is repeatable. `{{run}}` is built in: a short id, new in every replay and the same in all its steps, for data that must be fresh, such as `test+{{run}}@example.com`; the reply names the run when the file uses it. A name used in the steps that run but not given is refused before the first step, naming every one missing. A blank may hold an example after a colon, the wording the screen uses, which that message shows: `tap "{{day1:Tuesday}}"` is refused without a value as `needs 1 variable nobody gave: day1 (like "Tuesday")`, so an agent does not pass `Tue` to a button that says `Tuesday`. A name is letters, digits, `_`, `-` and `.`; anything else between braces is typed as it is, and a value is not read for names again, so `--var x='{{x}}'` types the braces. Variables are not secrets: they are in replies and failure messages. Use the environment variable above for a secret. In a `shell` step a value is shell text, so quote it in the file and give only values you trust. `secret_env` is never filled. A step other than an action runs on the replay's own device and lease: a `device` or `share` in the file is dropped. The SDK `replay` verb takes `file`, `from`, `vars` and `save: true`; relative paths are in the SDK's `cwd`. Decisions D60, D98 and D105.

`--screens <dir>` checks what each step left on the screen. The first replay keeps a screenshot after every step in the folder (`01.png`, `02.png`, ...); later replays compare each step's screen with its screenshot, and stop at the first step whose text changed:

```
$ phonedriver replay settings.steps --screens screens/settings
replayed 5 steps in 10.5 s
...
kept 5 screens in screens/settings; a replay with --screens screens/settings compares each step's screen with them
$ phonedriver replay settings.steps --screens screens/settings
error: step 5 of 5 (wait "Name") failed: its screen is not the one in screens/settings/05.png
changed: 2 regions, 35.7% of the screen
~ "General" → "About" at 201,85
+ "Name" at 59,161
...
hint: If this screen is correct, replace screens/settings/05.png with screens/settings/05.now.png. phonedriver saved the new screen to screens/settings/05.now.png.
```

Pixels that changed with no text in them (a pressed row, a scroll bar) do not stop a replay; the step's line says how many regions changed. Text is read only where some 8-pixel cell of a changed region differs by more than 30 grey levels on average: the same letters drawn a little heavier in one of two pictures are a pixel change with no text (decision D510). The status bar is left out (its clock, notification icons, battery and signal): the Android agent and the iOS runner report how far down it reaches. On an iOS Simulator the strip of the home indicator at the bottom is left out too, as in `assert pixels` (D692). The on-screen keyboard, on Android its toasts, such as the "pasted from your clipboard" bubble, and a heads-up notification, and on an iOS Simulator a notification banner are left out where either of the two screens has one (a banner on an iPhone or iPad itself is not left out and stops the replay), and the step's line says so: `· screen compared without: keyboard, toast, notification` (`keyboard (only on the kept screen)` when the other had none). So a toast of the app's own that changes or goes missing, and anything under a keyboard, do not stop a replay; check a toast's words with `wait`. A kept screen records those areas inside the PNG, so a screen kept by an earlier version records none: delete it to keep it again. A heads-up notification takes the screen's full width from the top to a little below its card, so nothing there is compared while one is down; a step whose target it covers can still tap the notification. Decisions D739, D745 and D880. On Android the focused field's text cursor is painted over where each screen drew it, so its blink does not stop a replay and the line says `caret`; a letter typed where the kept screen's cursor stood is still a difference. In a focused field with nothing in it, which tells no place for its cursor, one thin upright mark that differs is taken for the cursor. Decision D854. A screen that differs, in its text or only in its pixels, is looked at again every quarter second until it has stayed the same for 3 s or 5 s have passed, so the shading a tapped button keeps for a second leaves no note, so a switch still sliding, an app that drew nothing for two seconds or a picture the video encoder has not sharpened yet does not stop the replay; the screen that did stop it is kept beside the kept one as `05.now.png`, and a later replay whose step matches removes it; a screen about to be kept must first stay the same for 1.5 s. A step whose pixels really differ therefore takes up to 5 s longer. A screenshot of another size stops the replay, so keep the screens on the device type the replays run on. Text is read with the recognition of section 9, so on Linux it needs Tesseract. On a host that cannot read the text, screens that match pixel for pixel still pass and any change of pixels that stays stops the replay, with `text not compared:` and the reason. Decision D89.

#### Two phones in one run (experimental)

A scene is a steps file whose steps name who does them, for an app with two people in it: one sends, the other sees it. Drive both phones, each with `--device`, then save both journals as one file in the order the steps were done:

```console
$ phonedriver save live/chat.steps --as alice=emulator-5554 --as bob=emulator-5562
saved 7 steps to live/chat.steps
1. bob: launch dev.phonedriver.testbed
2. bob: open dev.phonedriver.testbed://tab/peer
3. alice: launch dev.phonedriver.testbed
4. alice: open dev.phonedriver.testbed://tab/peer
5. alice: type "see you at 6" into "Message"
6. alice: tap "Send to peer"
7. bob: wait "see you at 6"
the file holds one step a line: delete the line of a step that was a detour
replay the scene with `phonedriver replay live/chat.steps --as alice=emulator-5554 --as bob=emulator-5562`
```

Here `{{run}}` was then put after the typed text and after the text Bob waits for, so each replay sends a text of its own. `phonedriver replay` binds each name to a device and runs the steps in the file's order, one at a time:

```console
$ phonedriver replay live/chat.steps --as alice=emulator-5554 --as bob=emulator-5562
replayed 7 steps on 2 devices in 6.3 s, 1 typed text verified (run 402f1979)
1. bob    restarted phonedriver testbed
2. bob    opened dev.phonedriver.testbed://tab/peer
3. alice  restarted phonedriver testbed
4. alice  opened dev.phonedriver.testbed://tab/peer
5. alice  typed into @e32 · verified
6. alice  tapped @e33 "Send to peer"
7. bob    "see you at 6 402f1979" appeared after 1 tree read
screen now (bob):
device android:emulator-5562 · sdk_gphone64_x86_64 · Android API 37 · 411x923pt · portrait
app dev.phonedriver.testbed (phonedriver testbed)
...
@e34 text "Received"
@e45 text "see you at 6 402f1979"
```

That is the testbed's peer tab on two Android emulators (API 37), joined through the computer with `adb reverse` on the sender and `adb forward` on the receiver: 10 replays of 10 delivered, by the receiving app's own log. Start each phone's part with `launch --restart`: a replay stops at a step that changed the screen when it was saved and changes nothing now, such as opening a tab that is already open.

A wait on one phone for what the other caused is an ordinary `wait`: it starts watching when its turn comes, and its saved time limit holds (raise `timeout_ms` in the file for a network that takes longer). The scene has one `{{run}}`, so a text one phone types with it is the text the other waits for. Before the first step the replay checks every blank, every secret variable the steps name, and each person's app build on that person's device, and it refuses a name with no device, a name the file does not use, a name or a device given twice, a device that is not connected, and `--device` with `--as`. A scene's devices come only from `--as`: `PHONEDRIVER_DEVICE` is not read. A failure names the step, the person and the phone, shows that phone's screen, and says how to go on:

```console
$ phonedriver replay live/chat-fail.steps --as alice=emulator-5554 --as bob=emulator-5562
error: step 7 of 7 (bob: wait "see you at 7 048433d5") failed on android:emulator-5562: timed out after 5023 ms waiting for "see you at 7 048433d5" to appear
1. bob    restarted phonedriver testbed
2. bob    opened dev.phonedriver.testbed://tab/peer
3. alice  restarted phonedriver testbed
4. alice  opened dev.phonedriver.testbed://tab/peer
5. alice  typed into @e32 · verified
6. alice  tapped @e33 "Send to peer"
screen now:
device android:emulator-5562 · sdk_gphone64_x86_64 · Android API 37 · 411x923pt · portrait
...
@e46 text "see you at 6 048433d5"
hint: Do step 7 yourself as bob on android:emulator-5562. It is the last step.
```

A failure before the last step ends its hint with the command to go on, the `--as` pairs as given and `--from`.

A file with no `"as"` is replayed as before. A step names its person in the file as `"as": "alice"`, so a scene can be made or mended by hand from two saved files:

```console
$ phonedriver --device emulator-5554 save alice.steps
$ phonedriver --device emulator-5558 save bob.steps
$ sed 's/^{/{"as":"alice",/' alice.steps > a.steps
$ sed 's/^{/{"as":"bob",/' bob.steps > b.steps
$ cat a.steps b.steps > chat.steps   # then move each line to where it happens
```

Every phone's secret is read from the environment as `replay` reads it. When the scene ends, each phone is left as a one-device replay leaves it, held by the session until it has been idle 30 s, and `phonedriver release` lets go of both. The SDK `replay` verb takes `as`, an object from each name to a device, and with `save: true` it writes the scene.

```json
{"file": "chat.steps", "as": {"alice": "emulator-5554", "bob": "emulator-5558"}}
```

Every refusal of the command line holds for a scene. A scene is refused when `device` is given with `as`. The `launch --path` command refuses a scene, and `save` does not write one under `paths/`. Steps on two phones at the same moment are not in it: `save` writes one step after another. A scene can put an Android phone and a Simulator in one file: the steps are each platform's own (`launch`, `open`, `type`, `tap`, `wait` as saved on that phone), and the effect between them is the testbed's peer screen on both, joined through the Mac's loopback (decision D347). On an emulator and a Simulator it ran 5 of 5 with the receiving app's own log agreeing; two Simulators, a physical phone and two machines are not tried. Decisions D340 to D342, D345 to D347.

**Steps at the same moment, and how long a message takes (D1141, D1142).** A line `{"together": [step, step, ...]}` runs its steps at once, each on its person's phone over a connection of its own to the daemon, and the next line starts when all of them have finished. Each step of a block names a different person; a block in a block, an empty block, a step that names nobody, a step done by hand, and a step a block does not run are refused with their line before the first step runs. Blanks (`{{name}}`) and secrets in a block's steps are filled and checked before the first step like any other's. A wait, check or assert may carry `"within_ms": N`: it fails when what it waited for came more than N ms after the line before it was done, with the work after that line (`--invariant`) not counted (for a step of a block, after the line before the block), with the time it took and the budget, and its line says the time (`2. bob    saw "see you at 6" · 840 ms of 2000 ms`; `--json` lists them under `latency`):

```json
{"as":"alice","method":"act","params":{"action":{"kind":"tap","target":{"text":"Send"}}}}
{"together":[{"as":"bob","method":"wait","params":{"condition":{"appears":{"text":"see you at 6"}}},"within_ms":2000},{"as":"carol","method":"wait","params":{"condition":{"appears":{"text":"see you at 6"}}},"within_ms":2000}]}
```

A block runs `act`, `wait`, `check`, `assert`, `shell`, `setting`, `location` and `network` steps; a step in it is not healed and a tap in it is not sent again on a Simulator that dropped it. After a block, each step's reply is checked as any step's is (a crash or an app that left, `--stop-at-crash`), and every `--invariant` is held on each person's device. When steps fail, the others still finish, and the replay stops at the block naming each that failed, in the file's order (`bob's step of the together block (bob: wait for "see you at 6") failed: ...`). `--screens` and `--keep-going` read one device after each step, so a scene with a block is refused with them before the first step. `--chaos` interrupts no block and never the step just before a `within_ms` step, whose time its interruption would spoil. The time is the client's wall clock, so it includes the daemon's own time to read the screen, about one screen read; something that arrived while the work after the line before ran (an invariant's check) counts as arriving at once.

### Teaching a run by hand

A person who knows the way through an app shows it once on the phone, and the file replays with no model:

```console
$ phonedriver teach internet --app Settings
watching sdk_gphone64_x86_64 · do it on the phone, then press Enter here
  1 tap "Network & internet"
  2 tap "Internet"
  3 tap switch "Use Wi‑Fi"
ok saved internet.steps (4 steps, lands on "Internet")
$ phonedriver replay internet
arrived at "Internet" · 5 steps in 30.4 s
```

Each touch prints as the step it became, as it happens, so a wrong reading shows at once: a tap names what was under the finger by its label and role, as an agent would, and by its position only when nothing there has a name. A drag over a list is a `scroll`, elsewhere a `swipe`, and from the edge `press back`. A touch with two fingers or on nothing is printed with `?` and not saved. A touch on nothing is told at the next read of the screen, at most 2 s later, because a keyboard takes keys before the screen can be read with it: where that read has the keyboard under the touch, the line says `before the keyboard could be read: check the typed text for this key` instead, and it is not counted as unsaved. While a password or code field is on screen such lines leave out where the touch was. Decision D812. Text typed into a field becomes `type {{name:Ada}} --into textbox "Name"`: a blank named after the field, with what was typed as its example, so `replay internet --var name=Grace` types another value. A password, code or card-code field is never read: its step is a secret the replay reads from `PHONEDRIVER_SECRET_1`, as for `save`.

`--app` opens the app on its first screen before watching and makes that `launch` the first step, so the file replays from anywhere; without it the file starts where the person did. `teach` ends with Enter, with `phonedriver teach --stop` from another shell, or after 10 minutes with no touch; Ctrl-C ends it and keeps nothing. While it watches, no agent can drive the phone. The file is an ordinary steps file, ending with the landmark of the screen it ended on, and a name with no extension gets `.steps` (`replay internet` reads `internet.steps`). Decision D229.

On Android the touches are read from the device's own touchscreen (`getevent`, as the shell user), so they are a finger on the glass (run on one phone, an Honor X8, with a swipe and taps), or on an emulator the mouse in its window. `adb shell input tap` and phonedriver's own taps never reach that stream and are not taught. A control with no label of its own is kept by its app-given id and shown by the label across its row (`tap switch "Use Wi‑Fi"`). Touches are read with the screen upright; a touch while it is turned is printed as unmapped. Decision D230. Both of the kernel's multi-touch protocols are read; a single-touch screen is refused before watching starts, and a screen whose events give no touch for 3 s gets one line saying so, not silence (D256).

#### Replaying runs in GitHub Actions

The repository is also a GitHub Action. It starts an Android emulator on a Linux runner or an iOS Simulator on a macOS runner, installs your app, replays each steps file, and fails the job at the first run that stops. Each run's reply goes in the job summary, and the reply, the screen and the app's logs of a run that stopped go in an artifact (on Linux also `adb devices -l` and the end of the adb server's log), with a video of every run when `record` is `true`:

```yaml
jobs:
  replay:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: ./gradlew assembleDebug
      - uses: hridaya423/phonedriver@v0.2.0
        with:
          app: app/build/outputs/apk/debug/app-debug.apk
          runs: e2e/*.steps
          record: true
```

Inputs: `runs` (paths or globs, one a line), `platform` (`android` or `ios`), `app`, `api-level` (default 35), `device` (a Simulator name; default the first iPhone), `record`, `vars`, `screens` (a folder with a subfolder of kept screens for each run, under the run's name; a run with no subfolder keeps its screens in the artifact under `screens/`), `version` (default `latest`), `binary` (a phonedriver already on the runner) and `artifact` (the artifact's name). Outputs: `passed` and `failed`. Write the steps files with `phonedriver save` after a session on your own machine. A step that typed a secret names an environment variable (`PHONEDRIVER_SECRET_1`); give it to the Action step with `env:`, for example `PHONEDRIVER_SECRET_1: ${{ secrets.APP_PASSWORD }}`, and the replay types it. `vars` fills `{{name}}` in the files, one `name=value` a line; `{{run}}` needs no input.

**Which runs.** Each line of `runs` is one path or glob, spaces and all; `**` crosses folders on every runner. The lines are taken in order and a line's matches by their paths, character by character, so capitals come first. A file listed or matched twice runs once, and a path with no wildcard that is no file still counts as a run, which stops.

**A run's name** is its steps file's name without `.steps`; its reply, screen, video and screens in the artifact are called that. Where two files share a name, in upper and lower case too, they are numbered (`pay-1`, `pay-2`, in the order of their paths), the characters an artifact refuses (`" * : < > ? |`) become `-`, and a name ending `.logs` or `.adb` has `-` for that dot. A kept screens folder is looked for under the run's name and then, where no other file has the file's name, under that. The runner needs `python3`, which GitHub's runners have (D708).

### Fingerprint and Face ID on an emulator or Simulator

On an Android emulator, `phonedriver press fingerprint` touches the fingerprint sensor with the finger a test enrolls, and `phonedriver press wrong-fingerprint` with another. Enroll by opening fingerprint setup in Settings and pressing `fingerprint` until it says the fingerprint was added; after that the same key passes a fingerprint prompt or unlocks the emulator, and `wrong-fingerprint` fails it. When phonedriver is on another machine than the emulator (adb through `ADB_SERVER_SOCKET`), copy the file `.emulator_console_auth_token` from the home folder of whoever started the emulator into your home folder here: the emulator's console asks for it. A physical phone answers that its sensor takes its owner's finger. Decisions D63 and D68.

On an iOS Simulator the same two keys answer Face ID (or Touch ID): `press fingerprint` shows a face that matches, `press wrong-fingerprint` one that does not, and the system says `Face Not Recognised`. A Simulator with no face enrolled is enrolled by the first press, so when an app says Face ID is not set up, press `fingerprint` once and ask again. An iPhone answers that its Face ID takes its owner. Decision D69.

### A camera and a place for the device (emulator, Simulator)

The SDK `camera` call makes the back camera of an Android emulator show a QR code (`{ qr: "phonedriver://login/ab12" }`), a base64 PNG (`{ imageB64 }`, fitted whole and upright in the left 540 px of a white 4:3 frame, the part every app's stream shows), a screenshot of another device (`{ from: "emulator-5554" }`), or nothing (`{ clear: true }`). An app sees it the next time it opens the camera, so show the picture first and open the scanner after. It works on an emulator started by phonedriver, since that is where the camera is given a picture file; an emulator started by Android Studio, or restarted since, answers that and names `phonedriver start --device <avd name>`. A phone, the iOS Simulator and an iPhone have no camera phonedriver can feed and say what to use (a Simulator's photo picker, an emulator). On a machine with no display, `PHONEDRIVER_EMULATOR_ARGS="-no-window -no-audio"` is added to what `start` starts. In a scene, `{"as":"bob","method":"camera","params":{"from":"alice"}}` shows Alice's screen to Bob's camera; `save --as` writes that step itself when `camera` with `from` was used. Decisions D480 to D484.

The SDK `location({ at })` call puts the device there (latitude first) and `location({ clear: true })` lets it find its own place. `location({ route: "37.77,-122.41;37.78,-122.40" })` or a GPX string tells the device a place each second along the route in order, at `speed` meters a second (default 5, at most 600 s a walk; the refusal says the speed that fits), and ends when the walk does. Interrupting it (Ctrl-C, or a client that goes away) stops it at the next place, where the device stays until `location({ clear: true })` (D628). The reply is `ok location 10.01000,20.01000 · undo with location clear`. On Android it is proven on emulators only (a phone was probed by hand, not through phonedriver); an app sees it with the location permission it already has, and the first place is read back from the device before the reply says it took. After `clear` an app may still show the last place until the device finds a new one. On a Simulator it is `simctl location` (10 of 10 places and a 5 place walk in order read by the testbed's map screen on an iOS 26.5 Simulator). An iPhone is refused. Decisions D485 to D487.

The SDK `network({ profile })` call puts an Android emulator on `offline`, `2g`, `3g`, `lte` or `lossy` until `network({ clear: true })` or `network({ profile: "full" })` (`offline` is airplane mode, `2g`, `3g` and `lte` are the console's speed and delay; a phone, the Simulator and an iPhone are refused). `lossy` is a bad link, not a lossy one: the console's `network speed 128:384` (kbit/s up and down) and `network delay 300:1500` (each packet held 300 to 1500 ms), because the console cannot drop packets (D1144). The console reports these values back (`shell "emu network status"`), but on an API 37 emulator TCP connections to the computer (`10.0.2.2`) took the same time under `lossy` as at full speed, over Wi-Fi and over mobile data, so how much of the shaping reaches an app is not measured; `2g` and `3g` go through the same console commands. `network()` with no arguments prints the networks described above. An app on Android 17 needs `ACCESS_LOCAL_NETWORK` to reach the computer's own address. Decision D488.

### Turning the screen

`phonedriver press landscape` turns the screen on its side and `phonedriver press portrait` turns it upright; the reply is the screen as it is afterwards.

```console
$ phonedriver press landscape
ok pressed landscape · new screen
device sim:E02FE8A6-5F1E-405E-A263-2E828218BE5F · iPhone 17 · iOS 26.5 · 874x402pt · landscape
```

An app that supports one orientation only stays as it is, and so does an iPhone's home screen. On Android both keys turn auto-rotate off (`accelerometer_rotation`), because Android ignores a set rotation while it is on; turn it on again in the quick settings or with `setting`. A lane keeps the shape it was made with. Decision D78.

On an iPhone driven with nothing installed the same two keys work through the device's own service. With rotation lock on they are refused. That service cannot be asked how the device lies without turning it, so `press portrait` on a device that is already upright turns it a quarter and back, which can show for a moment. Decision D760.

### Recording the screen

On Android and on the iOS Simulator, `phonedriver record start` begins a video of the screen and `phonedriver record stop` finishes it and prints the file:

```
$ phonedriver record start -o run.mp4
recording the screen to /Users/me/run.mp4; `phonedriver record stop` ends it
$ phonedriver launch settings
$ phonedriver scroll down
$ phonedriver record stop
/Users/me/run.mp4
15.2 s, 1080x2424, 150 frames, 3.6 MB
steps: 2 with their times in /Users/me/run.mp4.steps.jsonl
```

The video is the H.264 stream the phone already sends, in an MP4 file, with no sound. It starts at the first full picture (a keyframe) the phone sends after `record start`, which phonedriver asks the phone's encoder for, so the file holds nothing that was on screen before the start. A screen that changed in the last second sends it within about 100 ms. A still screen needs none: the phone sends a full picture each time the screen stops changing, so a recording started on a still screen opens with that screen, and one that never changes shows it for its whole length. Only when an encoder ignores the request and pictures keep coming for a second does the file start from the last keyframe before the start, as releases before 0.1.7 always did, and then it can hold a few seconds of what was on screen before. The steps file has one line for each action that succeeded during the recording, such as `{"summary":"scrolled down","t_ms":11119}`: the summary line of the action's reply and when it began, in milliseconds on the video's clock. Text typed with `--secret` is not in it. Without `-o` the file goes to `~/.phonedriver/recordings/<id>.mp4` with `<id>.steps.jsonl` beside it, where a starting daemon deletes recording files and rows older than a day. `release` while the session's recording runs ends it: the file is kept, the reply to `release` names it, and a later `record stop` answers with its details once (D524; before, `record stop` said `the recording ended when the connection to the device did` and the video held two frames).

`record start --ripples` hands the video back at 60 frames a second with a ripple where each tap and long press went: a dot and a ring that grows and fades over 350 ms. `--fps N` (1 to 60) sets the rate, with or without ripples. The copy is made at `record stop`, on this machine, which decodes the video and encodes it again:

```
$ phonedriver record start --ripples -o run.mp4
recording the screen to /Users/me/run.mp4; `phonedriver record stop` ends it and makes the 60 fps copy with tap ripples
$ phonedriver tap "General"
$ phonedriver tap "About"
$ phonedriver tap "General"
$ phonedriver record stop
/Users/me/run.mp4
3.1 s, 1206x2622, 189 frames at 60 fps (154 from the device), 2.9 MB
steps: 3 with their times in /Users/me/run.mp4.steps.jsonl
ripples: 3 taps drawn
```

The rate is the file's: a screen that did not change gives no new picture, and the reply says how many pictures came from the device. On Android a rate above 30 also lets the phone's encoder take that many; a Simulator records at its own rate. Only touches phonedriver sent are drawn, not a person's finger, and swipes, scrolls and drags are not drawn. A copy that cannot be made leaves the device's own file and the reply says why. The copy takes time at the stop: about half the recording's length for a 1080x2424 recording on a 32-core Windows PC. A ripple is placed by when the tap was sent; on an emulator the screen's reaction can show about 0.3 s later. Decisions D1126 to D1128.

A turned screen ends the recording, and `record stop` says so. Stop a recording before you stop the daemon: a daemon that is killed leaves a file players cannot open. The Simulator records itself (`xcrun simctl io recordVideo`): it writes a frame only when the screen changes, so the video of a still screen has one frame, and a turned screen does not end it. An iPhone answers that recording it is not built. Decisions D59 and D66.

### A clean status bar for a recording (experimental)

Before a recording, `demo({ action: "on" })` sets the status bar to 9:41, a full battery that is not charging and full signal, with no notification icons. `demo({ action: "off" })` puts back what it changed:

```ts
await phone.demo({ action: "on" });
await phone.record("start", { path: "run.mp4" });
await phone.record("stop");
await phone.demo({ action: "off" });
```

```
demo on: 9:41, battery full, full signal, no notification icons. `demo off` puts it back
demo off: status bar overrides removed
```

With no action, `demo()` says whether the bar is dressed. Turning it on twice changes nothing the second time. There are no touch marks in this version: phonedriver's own taps and drags draw none in a recording, on Android or on the Simulator.

Before it changes anything, `on` writes down each value as it was in the `demo_before` table of `~/.phonedriver/store.db`, and `off` puts each back, deleting one that was absent. The record outlives the daemon: after a daemon stops or is killed, the next `demo` call and `doctor --device <id>` say `demo dressing is still on from <when>`, and `off` puts it back. Nothing else changes: notifications stay, and do-not-disturb is left alone.

On the Simulator it runs `xcrun simctl status_bar`, and `off` clears its overrides. If the bar already had overrides that phonedriver did not make, `on` refuses and names them. The Simulator's status bar has no notification icons.

On Android it turns on the system UI's demo mode (global `sysui_demo_allowed`, the `com.android.systemui.demo` broadcasts) and hides the notification icons with the status bar's own flag (`cmd statusbar send-disable-flag notification-icons`); the notification shade still lists every notification. `off` ends demo mode, puts the setting back and clears the flag (`demo off: global/sysui_demo_allowed back to 0, statusbar/notification-icons back to shown`). If the system UI says the bar is in demo mode already (its `DemoModeController` dump says `isInDemoMode=true`), or the notification icons are hidden already, `on` refuses. If `off` finds a value still not as it was, it says which and keeps the record, so another `off` tries once more. The flag outlives the daemon, as the setting does, until `off`. On the API 37 emulator the mobile signal is drawn as `3G` with full bars on some screens and not at all on others. `on` and `off` change settings and send broadcasts only. Before it ends demo mode, `off` hands the system UI the phone's real battery level and charger, since the system UI keeps the demo's last battery on the bar after demo mode ends; with a charger in, the system UI then shows its charging chip over the battery for up to about 3.5 s, and `off` answers once it is gone, about 4 s in all. `on` answers once the system UI says it is in demo mode and 1.2 s after that, once the notification icons have faded; `off` answers once the system UI says demo mode has ended and every value it wrote down reads as it was, and 3.6 s after that, for the chip. Neither reads the drawing itself. On an Android 17 (API 37) emulator with 6 GB, `off` answered over the real clock and battery with no chip in 9 of 9 rounds, five of them the first after a boot, at guest loads between 12.6 and 44.0 in all but one, and `dumpsys battery` read the same before `on` and after `off` in 9 of 9; with airplane mode on it was proven in 5 rounds on a 4 GB guest before the last change to `on`, and not re-run since. On a heavily loaded device `on` can answer while the notification icons are still leaving the bar (seen once in 9, at guest load 28: the screenshot taken as `on` answered still had both icons, the one 2 s later did not): on a slow device, take the screenshot a second or two after `on`, or look at it. After `off` the mobile signal can keep a `3G` label it did not show before, until the phone restarts. These were seen on the API 37 emulator; a phone's system UI is its maker's, and the one checked is the Honor X8's. On the Simulator the bar after `off` is the bar before, pixel for pixel. On the Honor X8 (Android 13, MagicOS) `on` dressed the battery (100 %), the signal and the icons, and `off` put every value back (3 rounds and a fourth, screenshots looked at before, on and after); its status bar has no demo clock, so the time stays real, and `on` says so in its line (`this status bar keeps its own clock, so the time stays real`) when SystemUI's `DemoModeController` dump lists no receiver for `clock`. After `off` the status bar service keeps one empty record (flags 0) until the system restarts; `sysui_demo_allowed` and `mDisabled1` read as before. A maker's system UI may have no demo mode at all, and then `on` changes nothing you can see.

An iPhone is refused, since iOS has no way to set its status bar. `demo` is an SDK and daemon call, not an MCP tool. Experimental: the words and the values may change. Decisions D315 to D317.

### Pin the environment a run depends on

A run that shows the date, the language or the theme looks different on another machine or another day. The SDK `env` call pins what it depends on, on an Android emulator or the iOS Simulator, and writes down what each value was:

```ts
await phone.env({
  action: "set",
  values: { locale: "de-DE", tz: "Europe/Berlin", clock: "24", font: "1.3", theme: "dark", animations: "off", demo: "on" },
});
await phone.env();
await phone.env({ action: "restore" });
```

```
ok pinned animations=off (was on), clock=24 (was default), font=1.3 (was 1.0), locale=de-DE (was en-US), theme=dark (was light), tz=Europe/Berlin (was Europe/London), demo=on
env pinned since 2026-12-01 22:53: animations=off (was on), clock=24 ...
ok put back animations=on, clock=default, font=1.0, locale=en-US, theme=light, tz=Europe/London, demo=off
```

The keys: `locale` (`de-DE`, `zh-Hans-CN`), `tz` (`Europe/Berlin`), `clock` (`12` or `24`), `font` (a scale, 1 is the default), `theme` (`light` or `dark`), `animations` (`on` or `off`), `time`, `battery`, `wifi` and `demo` (`on` or `off`, the status bar of `demo`). With no action, `env` says what is pinned, or what the device holds now. The Simulator pins `locale`, `clock`, `font`, `theme`, `time`, `battery`, `wifi` and `demo`: `tz` (it follows the Mac) and `animations` (iOS has none) are refused with that reason, and an app that is running keeps the language it started with. A font scale becomes the nearest of iOS's 12 text sizes, so `font=1.3` is the size `extra-extra-extra-large` (scale 1.35) and the pin reports `1.3`, what was asked, when the Simulator holds the nearest size (D532). A locale the Simulator's iOS has no data for is refused by name before anything is written (``locale=de-YY: this Simulator's iOS has no region `YY` ``, D563); an Android emulator is not asked.

`time` is a clock (`time=9:41`, `time=23:15`) or an instant with its zone (`time=2026-12-01T09:41:00Z`). `battery` is a level from 0 to 100, unplugged unless it ends `:charging` or `:charged` (`battery=15`, `battery=100:charging`). `wifi` is `on` or `off`. On an Android emulator, `time` sets only the status bar's clock (it puts the system UI in demo mode; refused on Android 8), `battery` changes what every app reads (`dumpsys battery`, put back with `dumpsys battery reset`), and `wifi` turns Wi-Fi itself on or off. On the Simulator all three change only the status bar (`simctl status_bar`): apps keep the Mac's clock, battery and network, and the reply says so. An instant is shown in the Mac's time zone. While `env` pins the status bar, `demo` on and off are refused, since either would change the pinned bar; `env` with `demo=on` dresses it under the pins and `demo=off` takes that dressing off. On an Android emulator, pinning a battery of 15 or less, unplugged, makes the system post its own low-battery notification, which stays in the shade after a restore. Decision D1135.

A `run.env` beside the steps file, or the file passed with `--env other.env`, holds pairs one `key=value` a line. `phonedriver replay run.steps` pins them before the first step and puts them back after the last, also when a step fails; its reply starts `env ... pinned for this run, from run.env` and ends `env put back ...`. `--no-env` pins nothing. A replay refuses to start when the device is pinned already (by an SDK `env` set, or by another run): restore it first, or use `--no-env`. The SDK `replay` verb does the same.

What was pinned is a row in the `env_before` table of `~/.phonedriver/store.db`. If the daemon is killed during a replay, the replay starts another and puts the device back through it. A replay stopped with Ctrl-C or killed, its daemon alive, has its pin put back by the daemon as soon as the call in flight ends (D533). If the replay and the daemon are both killed, the next phonedriver call that reaches the device from a new daemon puts it back; until then the device stays pinned. A pin that an SDK `env` set made stays until an `env` restore. Decisions D465 to D467. Not proven on a physical phone or an iPhone.

### Test personas: `replay --persona`

```
$ phonedriver replay register.steps --persona edge-unicode,rtl-arabic,long-names,leap-day,invalid-email
replay register.steps · 5 personas = 5 runs · 5 passed, 0 failed
ok edge-unicode
ok rtl-arabic
ok long-names
ok leap-day
ok invalid-email
```

A persona is a fixed set of values, kept in phonedriver: no model and no network. Write blanks in a saved run (a `set` step with a field value such as `Full name={{name}}`, or edit the file) and one `--persona` runs the whole file once for each, with the personas' values in those blanks. Every persona gives `{{name}}`, `{{first}}`, `{{last}}`, `{{email}}`, `{{phone}}`, `{{username}}`, `{{birthday}}`, `{{address}}`, `{{city}}`, `{{zip}}`, `{{company}}` and `{{bio}}`. The personas: `edge-unicode` (accents, CJK, an apostrophe and a plus in the address, an emoji sequence), `rtl-arabic`, `long-names` (values past the lengths forms plan for), `leap-day` (a birthday on 29 February) and `invalid-email`. A `--var` beats a persona's value. Before any step runs it refuses an unknown persona, a blank a persona does not give (`persona leap-day does not give {{promo}}`), and a blank in a step that types a secret that only a persona would fill: no persona fills a secret blank (a password a persona fills is not a blank). A run that fails keeps its first line of why and a screenshot in `personas-<file>/`, and the command exits non-zero; runs that all pass leave no folder. A persona run passes when every step of the file ran: end the file with a `check` or `wait` to make the app's answer part of it. It takes `--var` and no other `replay` option; the `.env` beside the file is pinned before the run and restored after it. Decisions D536 and D537.

### Shaking a run: `replay --chaos`

```
$ phonedriver replay checkout.steps --chaos 7:50
...
chaos seed 7 (50%): rotate before step 2, notification before step 3
```

Between steps, a seeded choice of: the screen rotated for three seconds, the app sent to the background and back, the app's process killed in the background and the app brought back (so what it restores after the system took its memory is tested), a low-memory signal, a notification, three seconds without Wi-Fi and mobile data (not injected on a device in airplane mode, such as one a scene put on `network offline`: it has nothing to cut, D492). The same seed injects the same ones in the same gaps (`SEED:PERCENT`, 30 percent without one). When a step fails, its message is followed by that line: the interruptions that came before it. Nothing is injected before a step that spends money, deletes or changes an account, and the settings an interruption changes are put back by the device itself, also if phonedriver is killed. On an Android emulator the kill is `am kill` after the home button, never a force stop, which would drop the saved state, and the next step waits for the app to have started again; an app that will not die there is brought back and the line says `kill skipped before step N (...)`. An app that comes back from its launcher on another screen than it left fails the next step, which is what the kill is for.

An iOS Simulator has the rotation, the background, the notification (a push) and the kill (the app is sent home, terminated and launched again). It has no low-memory signal phonedriver can send and no network of its own, so those two are skipped there and said, and so is an interruption with no app in front. A phone refuses. A seed picks from six kinds, so it picks other interruptions than in 0.1.8. Decisions D474 and D1123.

### The clipboard

The SDK `clipboard({ set })` call replaces the device's clipboard; with no `set` argument it reads. The text of `set` is an argument, not a secret: type a password with `type --secret` or the SDK `secret: true` option instead. Android and the iOS Simulator expose it, and a physical iPhone with nothing installed; a physical iPhone through the runner refuses. Lanes of one phone share one clipboard.

### Files to and from the device

Set `PHONEDRIVER_FILES` to the one folder that may exchange files with the device before the daemon starts. The SDK `files` call pushes a file from that folder, pulls a device file into it, or lists recent files:

```ts
await phone.files({ push: "cat.jpg" }); // to /sdcard/Pictures; the gallery shows it
await phone.files({ push: "report.pdf" }); // anything but a picture or a video goes to /sdcard/Download
await phone.files({ push: "cat.jpg", to: "downloads" });
await phone.files({ pull: "Download/invoice.pdf" }); // into the folder, under its own name
await phone.files({ list: "DCIM/Camera" }); // the 50 newest of one folder
```

Each transfer copies one file and prints a receipt: `ok copied cat.jpg to /sdcard/Pictures/cat.jpg, where the gallery shows it · 48213 bytes · sha256 ac40…`. A listing prints a line a file, newest first, `Download/invoice.pdf · 48213 bytes · 3m ago`, then how many files it left out for a name that cannot be pulled (a quote, `$`, a control character, over 200 bytes) and how many older ones. The contents are never in a reply, a trace or a saved step.

Android. An iOS Simulator lists and pulls its photo library (`files` with `list` or `pull: "DCIM/100APPLE/IMG_0005.JPG"`) and takes no push; a physical iPhone answers `unsupported`.

- **The folder.** A push reads only inside `PHONEDRIVER_FILES`: a name with `..`, an absolute path, or a link that leads out of the folder is refused. A pull writes only there, never over a file or a link that is already there. The folder is on the machine that runs the daemon.
- **The device.** A push writes to `Pictures` or `Download` and tells Android's media index, so a picture is in the gallery at once. A pull reads under `Download`, `Pictures` or `DCIM` and nowhere else: not `Android/data`, not `/data`. A file already on the device is not replaced.
- **Size.** 64 MiB a file. The daemon holds the file in memory to hash it, and the device takes no other call until the copy ends.
- **A physical phone.** The same folder rule applies on a physical Android phone; a physical iPhone answers `unsupported`.
- **Listing.** A listing reads the same three folders a pull does, skips hidden files and folders, and needs `PHONEDRIVER_FILES` set like a transfer: the folder is the one switch for files.

The SDK `files` call provides these operations; saved `files` steps replay them. Decisions D119, D129.

### Watch the phones in a browser

`phonedriver live` prints `live at http://127.0.0.1:<port>/#k=<key>   (this machine only; Ctrl-C to stop)`. Open that address in a browser on the same machine. The page lists each connected phone with its live screen, what the agent is doing, how long it has been working or idle, and the calls it made with their replies and timings. A phone no agent holds is not opened until you press `Show screen`. It listens on 127.0.0.1 only, checks `Host`, `Origin` and the key in the address on every request, and fetches nothing from any other address (D168). `--port` picks the port; with a fixed port its key is kept under the home, and otherwise each run gets a new key. When a call returns `needs_user`, the page shows what the phone needs and the fix. Beside the phone the page says in one line what the agent is doing and for how long (`Working 2.6 s`, `Idle for 34 s`, `The phone needs you`), with the daemon's own progress line under it; the run lists each call with its outcome (`new screen`, `no change`), the pauses between calls, and what the agent did after a failure; pointing at a line shows where its touch landed. `Inspect` (or `I`) boxes every element the agent last read, shows its element line beside it, and a click copies the command that taps it. With several phones the page shows them all and ranks the one that needs a person first; use the focus and wall views to switch. From another machine, forward the same port with `ssh -L`.

`phonedriver live --notify-link` also lets a click on a desktop notification open this page: it writes `live-focus-<pid>.html`, a page that goes to the address with its key, readable only by you, under the runtime root (`$XDG_RUNTIME_DIR/phonedriver`, fallback `$TMPDIR/phonedriver-<uid>`), and removes it on clean exit (Ctrl-C or SIGTERM). On macOS the click needs `terminal-notifier` (with Notification permission enabled), on Linux `notify-send` with actions and `xdg-open`; on Windows the toast opens it. Interactive clicks on those desktop daemons have not yet been verified live. Without the flag the key stays on the terminal alone. Decision D1137.

### A bug report

`phonedriver bug` writes what a person who reads an issue needs, from the calls the daemon kept for the device, as one HTML page with the steps file beside it:

```
$ phonedriver bug
ok wrote bug-2026-11-29-1412.html and bug-2026-11-29-1412.steps (11 s, 12 calls, 1 crash) · 5.3 MB · nothing was sent anywhere
$ phonedriver bug --md > report.md
```

The page opens from disk with no server and fetches nothing. At the top are the screen's video, each call on a timeline with a marker at each tap, and for the call under the playhead the elements it saw drawn over the screen, the one it touched, its reply, and how much each frame changed until it replied. A crash, or an app that stopped responding, is the banner. Under the timeline are the screen now, as a screenshot and with the source line of each element the app gives one for; the requests that failed; and the steps that replay the run, with `Copy steps` and `Download .steps`. `Copy bug report` copies the device, the app and its build, the numbered steps in the CLI's words with what each replied, and the last screen's lines.

`-o run.html` names the page, and the steps file takes its name. `-o` with a folder, or a name with no extension, writes both inside it. `--html` is accepted and changes nothing. `bug --md` prints the report as Markdown with the screen, the failed requests and the steps inside it, and writes nothing. `bug --text` prints the text block `Copy bug report` copies, writes the steps file, and says on stderr where. `--last 3` keeps the last three steps only, in every mode, and the report counts the earlier calls as not shown (D981).

The steps file holds the steps from the last launch of the app in front with `--restart`, or every kept step when there is none, which the report says, as `save` writes them, so `phonedriver replay <file>` does the run again with no model. A typed secret is in none of it: a step that typed one names the variable to set (`PHONEDRIVER_SECRET_1`), and a step only a person can do is named. The agent's own `save` still gets every step (D275). The video and the screenshot show what the screen showed: a password field the system masks stays masked, but a screen that showed a secret in clear shows it there too. No device id, no serial and no folder of this computer is written, a Simulator goes by its device type (`iPhone 17 Simulator`) and never by the name you gave it (D631; a name of 3 characters or fewer is replaced only where it stands alone), and your home folder and phonedriver's are written `~` and `<phonedriver home>` (D292). Nothing leaves this machine: sending the file is up to you. The page is owner-only (0600) on macOS and Linux. There is no `perf` section: this build has no `perf`. Decisions D502 to D505 and D1125.

The daemon keeps the calls in memory all the time it holds a device, so run `bug` in the session that met the bug; nothing is on disk before. The steps reach back 10 minutes (at most 1,000 calls), the video 30 s: a step older than the video shows its words and says there is no picture of it. When calls on the device came before the first step in the file, the report's head says how many and since when (`Not shown: 12 calls on this device before step 1, from 14:10:00 UTC. Step 1 is not where it began.`). Times in the steps are UTC and say so; the page shows them in your time zone and names it. Each step's picture is the screen that step left: a frame is placed by when the phone showed it, read from the phone's own clock, not by when it reached the computer. When the phone sent nothing after the last picture, the picture is dimmed and says how much older it is than the moment shown. A device with no video stream (the iOS runner tier, a Simulator, an iPhone) gets a page with the calls and the screens drawn from what phonedriver read, and says so. The page was checked in Chrome; other browsers were not tried. Crash reports on an iPhone are on the phone and are not read.

On a Simulator, macOS can write a crash report well after the app is gone (24 s was seen on a busy Mac). When an action ends on the home screen with no report yet, `bug` waits for it, up to 40 s after that action, and then names the crash; the action's reply and the `replay` line of that step do not. macOS also stops writing reports for an app that has crashed many times (it logs `Log limit exceeded`), and then no crash of it is named.

### Shell

`phonedriver shell "cmd uimode night yes"` runs a command on the device and prints the exit code, the output (cut at 40 lines; `--grep`, `--head`) and what changed on screen. A command that only reads (`dumpsys`, `getprop`, `pm list`, `content query`, `cmd appops get`, `am get-*`, `sed` without `-i` or `w`, `grep`, and the like, joined by `|` or `;`) skips the wait and prints no screen part; a `|` or `;` inside quotes is text, not a join; a command the list does not know is treated as one that writes (D1202). On Android it runs in the agent already on the device, not in a new `adb shell`. On an iOS Simulator, `shell "simctl ui appearance dark"` fills in the device for `simctl` subcommands that act on the Simulator alone: `ui`, `openurl` (not a `file:` URL), `privacy`, `location`, `status_bar`, `launch`, `terminate`, `uninstall`, `listapps`, `appinfo`, `get_app_container`, `pbcopy`, `pbpaste`, `keychain reset` and `io enumerate`. The Simulator's own settings and log need nothing set either: `defaults read -g AppleLocale`, `defaults write com.example.app Flag -bool YES` and `log show --last 1m` run as one program in the Simulator, with no pipes or `;`, and no argument that names a file. A Simulator's programs run on the Mac as your Mac user and reach its files, so by default `shell` refuses anything else: another program, `simctl spawn`, and the forms that read or write a Mac file (`install`, `addmedia`, `push`, `io screenshot` and `recordVideo`, `keychain add-cert` and `add-root-cert`, `launch --stdout` and `--stderr`). The verbs do those jobs: `apps install`, `apps notify`, `screen capture`, `record`. To allow them, start the daemon with `PHONEDRIVER_HOST_SHELL=1` (run `phonedriver daemon stop` first if one is running). Then any command runs inside the Simulator through `simctl spawn`, through its shell where it has one; iOS 26 Simulators have no shell, so there a command is one of the Simulator's own programs with its arguments (`defaults read -g AppleLocale`, `log show --last 1m`, `launchctl list`, `notifyutil -p <name>`), with no pipes, `;`, redirection or `$`. On an Android emulator, a command that starts with `emu` goes to the emulator's console instead of the device's shell, as `adb emu` does: `shell "emu geo fix -122.41 37.77"` puts the emulator at that longitude and latitude, `emu sms send 5551234 hello` delivers a text message, `emu power capacity 15` sets the battery. The console takes `geo`, `sms`, `power`, `network speed`, `delay` and `status`, `sensor`, `rotate`, `finger` and `avd name` and `status`; the rest, which include commands that write files on the computer or end the emulator (`screenrecord`, `network capture`, `redir`, `kill`, `avd snapshot`), need `PHONEDRIVER_HOST_SHELL=1` too. A console command is one line: a line break in it is refused. A phone has no console. A physical iPhone has no shell. See `docs/bench/history/shell.md` and decisions D21 and D108.

### Tests in TypeScript and Python

`packaging/sdk-ts` (`phonedriver-sdk`, ESM and CommonJS, Node 18 or later) and `packaging/sdk-py` (`phonedriver-sdk`, Python 3.9 or later, synchronous and asyncio), both version 0.2.1 and without runtime dependencies, let a team write a mobile test in the language it already uses, with no model in the loop. Neither is published.

**Transport.** `connect()` opens the daemon's socket (the named pipe on Windows) and speaks [protocol.md](protocol.md) to it (D1042). When no daemon listens, the binary starts one with `phonedriver devices --json`: `bin`, else `PHONEDRIVER_BIN`, else `phonedriver` on the `PATH`, else the newest binary the npm launcher has cached (`npx -y phonedriver --version` downloads it; D1212). Each phone is a session of its own, which holds the lease on its device until `close()` runs or the test process dies. The device is `device`, else `PHONEDRIVER_DEVICE`, else the only one connected. Calls on one phone run one at a time; a call with no answer in `callTimeoutMs` (`call_timeout`, 300 s) is a `ServerError`.

**Calls.** One per verb: `launch`, `open`, `find`, `tap`, `type`, `set`, `scroll`, `swipe`, `press`, `back`, `clear`, `batch`, `wait`, `check`, the `assert_*` verbs (`assertText`, `assertValue`, `assertAudit`, `assertPerf`, `assertStorage` and the others), `replay`, `bug`, `logs`, `shell`, `apps`, `devices`, `release`, `checkpoint`, `rewind`, `fork`, `forkList`, `forkRm`, `clipboard`, `files`, `setting`, `network`, `location`, `camera`, `env`, `demo`, `record`, `where`, `perf`, `storage`, `drain`, `routes`, `expect`, `screen`, and `call(name, args)` for a verb by name or any daemon method. Calls that act take `timeoutMs` and `noSettle`. TypeScript takes options as an object in camelCase (`maxLines`); Python takes keywords in snake_case (`max_lines`, and `in_`, `as_`, `from_` for the Python keywords).

**Replies are fields.** Every reply has `.text`, a short rendering for people, and `.data`, the daemon's object. `screen` capture writes the PNG and returns a `Screenshot` with `.png`, `.width`, `.height` and `.save(path)`, while `screen` resolve returns a `Reply` with the substituted text. `find` returns the matching elements: `ref`, `role`, `label`, `value`, `hint`, `id`, `bounds`, `state`, `actions`, `source`. `check` returns a `Reading` (`label`, `value`); with `equals` it throws `NotAsExpected` when the element reads another value, and it touches nothing. `devices`, `apps` and `logs` have their lists and fields, `shell` has `exit`, `stdout` and `stderr` (a nonzero exit is not an error), `batch` has `.steps`, `replay` has `.steps`, `.ms`, `.verified`, `.assertions`, `.latency`, `.arrived` and `.devices`, and `record` has `.path` and the video's fields.

**Refusals.** A call phonedriver refuses throws `PhonedriverError`, or the subclass for its kind (the table in [protocol.md](protocol.md#errors): `NoDevice`, `AmbiguousDevice`, `DeviceGone`, `NeedsUser`, `StaleRef`, `NotFound`, `Ambiguous`, `OffScreen`, `VersionMismatch`, `Unsupported`, `NotSettled`, `Timeout`, `AutomationConflict`, `Transport`, `NotReached`, `NoApp`, `UnknownKey`, `DeviceDriven`, `Disabled`, `NotFocused`, `PointOffScreen`, `Refused`, `Crashed`, `NotAsExpected`, `NotPicked`, `NotSet`, `InvalidParams`, `AssertFailed` and `Interrupted`). It has `code`, `kind`, `reason`, `hint`, `screen` and `data`. A `batch` that stops throws the failed step's error with `data.step`. A daemon that cannot be started or that goes away is a `ServerError`.

**Secrets.** `type` with `secret` and `set` fields with `secret` send the text in the request to the daemon, never on a command line; the daemon masks it in every reply, error and trace. The SDKs keep no copy and write no log.

**What runs the binary.** `replay` (and `save: true`), `launch` with `path` or `vars`, `bug`, and `screen` with `command: "resolve"` run the command line in the SDK's session; a failure is typed by its exit code.

**In a test runner.** `connect` in a `before` hook and `close` in an `after` hook (node:test or Vitest), or `withPhone(async (phone) => ...)`. In pytest the installed package registers a `phone` fixture that connects before each test and closes after it; `--phonedriver-device`, `--phonedriver-bin` and the `phonedriver_options` fixture set its options.

**`assert`.** `assertText(text)`, `assertNoText(text)`, `assertValue(target, expected)`, `assertScreen(landmark)`, `assertAudit()`, `assertNetClean()`, `assertNetSeen(request)`, `assertPerf(limits)` and `assertStorage(checks)` (`assert_text` and so on in Python) hold the screen to a condition and touch nothing. `assertText`, `assertValue`, `assertScreen` and `assertNetSeen` take `timeoutMs` (`timeout_ms`), how long to wait for it to hold: 5 s by default, 0 reads once. One that does not hold throws `AssertFailed` (in Python also an `AssertionError`) with `data.kind`, `data.expected`, `data.actual` and `data.waited_ms`.

**MCP.** `phonedriver mcp` exposes exactly four tools: `snapshot` (`device?`, `json?`), `screen` (`device?`, `annotate?`, `resolve?`), `act` (`device?`, `action` with 8 action kinds) and `devices` (no arguments). The SDK `screen` verb wraps its MCP tool using its `string` option and `devices` matches its tool; `snapshot` and `act` are listed under `unwrapped_tools`; `resolve` is listed under `not_in_sdk.screen`. All other operations above are daemon methods or CLI-backed verbs. `act` exposes `tap`, `type`, `press`, `swipe`, `drag`, `scroll`, `set` and `pinch`; beyond its required target, `tap` exposes only `count` (1 to 10 taps, 80 ms apart) and `long` (hold milliseconds, at most 10000). `type` with empty `text` and `into` clears the field (empty text without `into` is refused, and `secret` with empty text is refused); the CLI `clear` verb and internal `Action::Clear` remain. `open` and `launch` remain daemon/CLI/SDK actions, not MCP tools. `act` returns a screen diff by default; `type` and `set` also include the full snapshot state, and a picture is attached when `observation.empty` is true. Errors keep `message`, `hint` and `data.screen`. Cancellation sends the daemon cancel, blocks the next tool call until the in-flight call settles, and sends no reply for the cancelled call; reconnects never replay an in-flight call.  No MCP action has a default human-approval gate. Only four device operations could require confirmation: disabling the network, factory reset, system reset including reflash, and reboot or power off. None is exposed by these MCP tools. The `initialize` result includes `instructions` and `serverInfo.title`. Each tool has a top-level `title` and an `annotations` object. The tool results use text and image content blocks. No tool defines `outputSchema` or `structuredContent`, because a structured duplicate would add cost without new information.

**Kept in step.** `packaging/sdk/verbs.json` and `packaging/sdk/errors.json` describe the verbs, their arguments and the error kinds. `node packaging/sdk/generate.mjs` writes both SDKs' verb and error layers from them, and `--check --bin target/debug/phonedriver` fails when a committed file is stale or when the wrapped MCP tools' names or arguments differ from what `phonedriver mcp` serves; `packaging/sdk/check-tools.mjs` does that comparison. `packaging/sdk/wire.json` lists what each verb sends, both SDKs' tests hold to it, and `daemon::the_daemon_takes_every_request_the_sdks_send` fails when the daemon does not take a method or a parameter in it.

## Flags the sections above do not name

`phonedriver <verb> --help` lists every flag of a verb. These are the ones no section here describes.

| Flag | What it does |
|---|---|
| `--expect-change MS` (every command) | How long an action waits for its first visible change; default 500. |
| `tap --role ROLE`, `find --role ROLE` | With a text target, only an element with this role (`button`, `cell`, `textbox`, ...). |
| `tap --count N`, `tap --long MS` | Tap N times, 80 ms apart; hold the press for MS milliseconds. |
| `swipe --distance F`, `swipe --fast` | The share of the screen to cross, 0 to 1 (default 0.5); a quick drag, which lets a list fling. |
| `pinch --at TARGET`, `pinch --distance F` | The center of the pinch (`@ref`, `x,y` or text; default the middle of the screen); how far apart the fingers end (`out`) or start (`in`), as a share of the screen's shorter side (default 0.5). |
| `record -o FILE` (`--output`) | With `start`: write the video to this path on the daemon's machine instead of under `recordings/<id>.mp4`. |
| `apps notify --file PATH` | Read the push notification's JSON from this file. |
| `shell --time-limit SECONDS` | Kill the command after this long (default 30, at most 600). |
| `bug -o PATH` (`--output`), `bug --video PATH` | Where to write the page (or a folder for it; `bug-<date>-<time>.html` in the current folder by default); also write the kept video, about the last 30 s, to PATH (`.mp4`, or `.h264` for the raw stream). |
| `daemon --detach` | Run detached from the terminal. The CLI starts the daemon this way when none is running. |
| `daemon --stdio` | The host's side of a [device on another machine](#use-a-device-on-another-machine): speak the daemon's protocol on stdin and stdout, for `ssh host phonedriver daemon --stdio`. |
| `daemon --trace-full`, `--trace-screens`, `--trace-pictures [BOOL]` | Keep observation text and text targets in `events`; keep a copy of every screenshot as a `blobs` row; keep before/after pairs of changed actions (`--trace-pictures=false` turns the pair capture off). `PHONEDRIVER_TRACE_FULL`, `PHONEDRIVER_TRACE_SCREENS` and `PHONEDRIVER_TRACE_PICTURES` set the same. |
| `farm up --config FILE` | Read this file instead of the nearest `config.toml`. |
| `ios setup --download-ddi`, `ios setup --ddi FOLDER` | Without Xcode: download the developer disk image once from a pinned commit, checked against pinned SHA-256 hashes (D96); or mount it from a folder that holds Xcode's `BuildManifest.plist`, `Image.dmg` and `Image.dmg.trustcache`. |

## Remove phonedriver

`init` and `start` write the server entry into each agent they find, and nothing else outside the phonedriver home. `init --remove` takes it out again, one line for each agent (`--dry-run` shows what it would do):

```
$ npx -y phonedriver init --remove
Claude Code  removed the server, for every project
Codex        nothing to remove
Cursor       removed `phonedriver` from /Users/you/.cursor/mcp.json · removed the skill at /Users/you/.agents/skills/phonedriver/SKILL.md
VS Code      not found
Gemini CLI   nothing to remove
```

It removes only what `init` could have written: a `phonedriver` entry that runs `phonedriver mcp` or `npx -y phonedriver mcp` (with any `env` you added to it), and a `SKILL.md` whose text is this version's. Another command under that name, a skill with other text or behind a link, and a file that is not plain JSON are left, and the line says so. In a JSON file only that entry is cut out: the other bytes, the permissions and a symlink stay, and an empty `mcpServers` or `servers` object may remain. It does not remove a plugin, the daemon's folder, the cached downloads or anything on a device. By hand, or for a skill of an older version:

| Where | What is there | Remove it with |
|---|---|---|
| Claude Code | the server, for every project | `claude mcp remove --scope user phonedriver` |
| Codex | the server | `codex mcp remove phonedriver` |
| Cursor | `phonedriver` under `mcpServers` in `~/.cursor/mcp.json` | delete that entry |
| VS Code | `phonedriver` under `servers` in `mcp.json` in VS Code's user folder (`~/Library/Application Support/Code/User` on macOS, `%APPDATA%\Code\User` on Windows, `~/.config/Code/User` elsewhere) | delete that entry |
| Gemini CLI | `phonedriver` under `mcpServers` in `~/.gemini/settings.json` | delete that entry |
| the skill, only if you ran `init --skill` | `phonedriver/SKILL.md` in the agent's skills folder: `~/.claude/skills`, `~/.copilot/skills` or `~/.agents/skills` | delete the `phonedriver` folder there |

Then stop the daemon and delete its folder:

```sh
phonedriver daemon stop
rm -rf ~/.phonedriver "${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}"/phonedriver*
```

The single root (`~/.phonedriver`, or `$PHONEDRIVER_HOME` when absolute) holds: `config.toml` (user-written; created empty on first initialization), `daemon.log` (+ `daemon.log.1` when rotated), `store.db` (SQLite WAL schema 1 `phonedriver-store-v1`; `store.db-wal`/`store.db-shm` while open), `blobs/sha256/ab/cd/<hash>` (pictures and trace screenshots), `recordings/<id>.mp4` with `<id>.steps.jsonl`, and `cache/` (`tmp/`, `platform-tools/`, `ddi/`, `simio/`, `cmio/`, `runner/` with `logs/`, `camera/`, `sims/`). Root and every directory are 0700 and every file 0600 on Unix. Runtime (`daemon.sock`, `daemon.lock`, `live-*.key`, `live-focus-*.html`) lives outside the root in `$XDG_RUNTIME_DIR/phonedriver` or the `$TMPDIR/phonedriver-<uid>` fallback (`/tmp` when unset), mode 0700. `store.db` is the single source of truth for devices, sessions, events, actions, blobs, recordings, checkpoints, settings-before, demo-before, env-before, tokens, forks, default-device and wifi state. Retention on daemon start and every 6 hours: events/actions 7 days, recordings 24 hours, cache tmp/camera 24 hours, picture blobs 256 MiB oldest-first; unreferenced blobs/files are collected by reachability; checkpoints and Simulator forks stay until removed. Old/foreign entries in the root and a newer store schema are refused with a clear message; there is no migration. No `~/Library` or XDG config/data/state/cache roots are used.

`npx phonedriver` keeps the versions it downloads: each start deletes the ones older than the newest two (never the one it runs). They are under `<cache>/<version>/` in `~/Library/Caches/phonedriver/npm` on macOS, `%LOCALAPPDATA%\phonedriver\npm` on Windows, and `$XDG_CACHE_HOME/phonedriver/npm` (`~/.cache/phonedriver/npm`) elsewhere; `PHONEDRIVER_NPM_CACHE` moves it. Delete the folder, or the versions you do not use.

What phonedriver put on a device stays there until you remove it:

- **Android.** The helper jar `phonedriver-agent-<hash>.jar` and the owner file `phonedriver-owner` in `/data/local/tmp`, and `phonedriver-install.apk` after an `install`. `adb shell 'rm -f /data/local/tmp/phonedriver-*'` removes them. A newer phonedriver replaces an older jar by itself.
- **iPhone or iPad.** The runner app, signed as `dev.phonedriver.runner.<team ID>.xctrunner` (or your `PHONEDRIVER_BUNDLE_ID` with `.xctrunner`). Delete it from the home screen like any app.

## Development

```sh
blaze build
BLAZE_TESTS=all blaze test
cargo clippy --all-targets -- -D warnings
```

Each crate's integration tests are one binary, `all`, with a module per file: one file's tests are `--test all replay::`. CI runs them with `cargo nextest run --workspace --profile ci`, each test in a process of its own (`.config/nextest.toml`).

Tests that need a device are ignored by default. Set `PHONEDRIVER_TEST_DEVICE` (for example `android:emulator-5554` or `sim:<udid>`) and pass `--ignored`. [`AGENTS.md`](AGENTS.md) holds the rules for working in this repository.
