# XDG Base Directory roots spike (D1442)

Goal: replace D1441's single `~/.phonedriver/{data,state,cache,run}` tree with five roots resolved from the XDG Base Directory Specification on macOS and Linux and from Windows Known Folders on Windows. The user decided macOS also uses XDG roots (not `~/Library`), `PHONEDRIVER_HOME` overrides all five as `{config,data,state,cache,run}`, and `XDG_RUNTIME_DIR` on macOS falls back to `$TMPDIR/phonedriver-<uid>` in a 0700 directory. Old data was already cleaned, so there is no migration.

Primary sources read: XDG Base Directory Specification v0.8 (absolute env values, relative ignored, empty/unset defaults, `XDG_RUNTIME_DIR` user-owned 0700, no default); Apple File System Programming Guide / `FileManager.SearchPathDirectory` (`Application Support`, `Caches`, `Logs`); Microsoft `KNOWNFOLDERID` and Known Folders (`RoamingAppData`, `LocalAppData`); clig.dev (XDG spec for configuration, HOME/TMPDIR, avoid commandeering environment names). Raw run outputs are in `docs/spikes/xdg-home/` (`matrix.json`, `matrix.txt`, `edge.json`, `edge.txt`, `ergonomics.txt`, `cache-disposability.json`, `compliance-*.json`, `real-default-*`, `final-verification.json`, `gate.json`). The throwaway survey harness under `spikes/xdg-home/` was deleted after this report was written.

## 1. Resolution matrix (`matrix.json`, `matrix.txt`)

| Environment | config | data | state | cache | runtime | notes/sources |
|---|---|---|---|---|---|---|
| all `XDG_*` unset/empty (real Mac) | `~/.config/phonedriver` | `~/.local/share/phonedriver` | `~/.local/state/phonedriver` | `~/.cache/phonedriver` | `$TMPDIR/phonedriver-<uid>` (here `/var/folders/.../T/phonedriver-501`) | fallback note; defaults |
| all `XDG_*` relative | same defaults | same | same | same | fallback | each relative value ignored with note |
| all `XDG_*` custom absolute | `$XDG_CONFIG_HOME/phonedriver` | `$XDG_DATA_HOME/phonedriver` | `$XDG_STATE_HOME/phonedriver` | `$XDG_CACHE_HOME/phonedriver` | `$XDG_RUNTIME_DIR/phonedriver` | sources `XDG_*` |
| only `XDG_CONFIG_HOME` custom | custom | default | default | default | fallback | partial override changes one root |
| `PHONEDRIVER_HOME` absolute | `$PHONEDRIVER_HOME/config` | `$PHONEDRIVER_HOME/data` | `$PHONEDRIVER_HOME/state` | `$PHONEDRIVER_HOME/cache` | `$PHONEDRIVER_HOME/run` | all sources `PHONEDRIVER_HOME` |
| `PHONEDRIVER_HOME` relative | defaults | defaults | defaults | defaults | fallback | ignored with note |
| `HOME` with spaces | all five under `/tmp/pd-xdg-test/home with spaces/...` | same | same | same | fallback | resolved and used |
| `TMPDIR` custom, `XDG_RUNTIME_DIR` unset | defaults | defaults | defaults | defaults | `$TMPDIR/phonedriver-<uid>` | fallback |
| `TMPDIR` unset | defaults | defaults | defaults | defaults | `/tmp/phonedriver-<uid>` | fallback |

Spec clauses: absolute-path validation and defaults (`XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`; relative values invalid/ignored); `XDG_RUNTIME_DIR` has no default and must be owned by the user with mode 0700, hence fallback to a private per-user directory under `$TMPDIR` or `/tmp`. Windows resolution uses `%APPDATA%\phonedriver` (text config) and `%LOCALAPPDATA%\phonedriver\{data,state,cache,run}` plus `PHONEDRIVER_HOME\{config,data,state,cache,run}` overrides; this branch was compiled but not executed on a Windows host.

## 2. Lifecycle map and retention

| Artifact | Root | Writer / reader | Deletion consequence | Retention |
|---|---|---|---|---|
| `phonedriver.toml` | config | person / config lookup (`farm::config::find`) | defaults used; user settings lost | explicit; only file in config |
| `traces/<ulid>.jsonl` (+ trace PNGs) | data | daemon trace / `why`, `bug`, `replay` | past calls unavailable to reports | 7 days |
| `pictures/<ulid>/` (`manifest.jsonl`, pairs) | data | daemon pictures / `why`, `bug`, `save` | screenshots in reports missing | 256 MiB oldest-session budget; repair on startup |
| `recordings/<device-key>/` MP4 + steps | data | daemon/CLI recording / `record stop`, `save` | recordings gone | 24 h |
| `checkpoints/<device-key>/<name>/` | data | actor checkpoint / rewind/list/rm | saved app state gone | explicit removal |
| `sims/` | data | iOS fork tooling / device list | simulator forks gone | explicit `forkRm` |
| `manifest.json` (schema 1, `phonedriver-xdg-v1`) | state | `ensure_home` / `paths`, `doctor`, every launch | home treated as uninitialized or legacy | durable |
| `logs/daemon.log`(+`.1`) | state | daemon stderr / `doctor`, person | logs gone | rotates at 4 MiB |
| `logs/runner/<udid>.log` | state | runner launcher / `doctor` | runner diagnostics gone | per simulator/device |
| `settings-before/`, `demo-before/`, `env-before/` | state | actor restore records / `restore`, `doctor` | restore state lost | explicit restore/removal |
| `runner-tokens/<udid>.token` | state | daemon / runner reuse hello | runner cannot be trusted/reused | 0600, recreated on start |
| `forks.json`, `default-device`, `start-wifi`, `ios-wifi`, `ios-wifi-pairing/`, `xctest-log-off-*` | state | daemon/CLI state files | respective preference/pairing lost | durable |
| `tmp/`, `camera/`, `platform-tools/`, `ddi/`, `simio/`, `cmio/`, `runner/` | cache | daemon/helper build/tools | rebuilt on demand | tmp 24 h; others rebuild |
| `daemon.sock`, `daemon.lock`, `live-*.key`, `live-focus-*.html` | runtime | daemon/socket/notify | daemon leaving; live session ends | process/session lifetime; no durable data |

## 3. Cache disposability (`cache-disposability.json`)

On an isolated home for `emulator-5560`: deleting the whole cache root removed 1 tmp screenshot file (58,725 B); data and state were intact (checkpoint `cachecheck` survived). After restarting the daemon, `snapshot`, `launch`, `shell`, `screen capture`, `record start`, tap, `record stop`, `bug --html`, and checkpoint list/save/rm all exited 0. The cache rebuilt 1 tmp file (58,841 B), data grew from 479,177 B to 986,843 B with new session pictures/recordings, and state stayed intact. Conclusion: cache is safe to delete at any time; no durable artifact lives there.

## 4. Compliance and structure gate

`compliance-real-default.json`: 22 directories, 19 files, 0 violations (all directories 0700, all files 0600). `compliance-cache-home.json`: 20 directories, 23 files, 0 violations. `compliance-fresh-edge.json`: 18 directories, 5 files, 0 violations. Checks cover mode bits, root containment, config root holding only `phonedriver.toml`, runtime root holding only socket/lock/live entries (no durable files), and manifest presence. Secret canary `hunter2` scan over the real default roots: 0 files. Old `~/.phonedriver` absent. No `~/Library` directory was created by the binary (the pre-existing `~/Library/Caches/phonedriver/npm` from the npm launcher was left untouched).

Structure gate (`gate.json`): `rg` over `crates/cli/src`, `crates/ios/src`, `crates/android/src` for direct `.join("traces"|...)` and `home.join` produced 11 matches, all allowed non-root constructions: helper executable names inside cache roots (`simio`/`cmio`), `platform-tools` inside an unpacked archive, the person's editor config in `init.rs`, Android AVD/SDK paths in `daemon/android.rs`, and a trace test's tmp path. No direct home-path construction remains outside `crates/core/src/home.rs`.

## 5. Ergonomics walkthrough (`ergonomics.txt`)

Fresh environment (`HOME=/tmp/pd-xdg-test/ergo/home`, `TMPDIR=/tmp/pd-xdg-test/ergo/T`, all XDG/PHONEDRIVER vars unset):

- `phonedriver paths` exits 0 without creating anything, prints config/data/state/cache/runtime with source, the `XDG_RUNTIME_DIR is unset; using the per-user runtime fallback ...` note, manifest state `not created yet; the next daemon command creates schema 1 (phonedriver-xdg-v1)` or after a run `schema 1 ("phonedriver-xdg-v1")`, config file, traces, pictures, recordings, checkpoints, sims, logs, tmp, and socket.
- `phonedriver --json paths` prints `roots`, `sources`, `paths`, `notes`, `manifest {path, exists, schema, layout, supported, error}`, `schema: 1`, `layout: "phonedriver-xdg-v1"`.
- `phonedriver --help` lists `paths` in the command groups.
- `phonedriver doctor --json --device android:emulator-5560` includes check `home roots` with all five roots/notes and `home manifest` with `schema 1 (phonedriver-xdg-v1)` at `<state>/manifest.json`, plus socket check mode 600 in a directory of mode 700.
- Missing-file errors: `phonedriver replay /tmp/.../missing.steps` exits 1 with the absolute path, OS error, and offered next action `save a run with phonedriver save <name>.steps`; missing checkpoint errors include the absolute checkpoint path and `phonedriver --device <id> checkpoint list`.

## 6. Edge cases (`edge.json`, `edge.txt`)

- Missing roots: created 0700, manifest 0600, `paths` and `devices` exit 0.
- Read-only root: exits 2 with `cannot create <absolute path>: Permission denied (os error 13). Check the directory's permissions or set another root with PHONEDRIVER_HOME or the XDG_* variables; run phonedriver paths to see every root.`
- Symlink root: data root symlink resolved and used; files created in target.
- Spaces in path: resolved and manifest created; all commands work.
- Long runtime path (105 bytes): Unix `sun_path` limit hit; socket shortened to `$TMPDIR/.../phonedriver-<hash16>/daemon.sock` (65 bytes), and `paths` prints a note naming both the long path and shortened socket.
- Read-only runtime dir falls back with error advice; no file outside roots.

## 7. Real default run and platform coverage

Real default home after cleanup had no `~/.phonedriver` and no phonedriver XDG dirs initially. The new binary created `~/.config/phonedriver` (config, empty), `~/.local/share/phonedriver/{traces,pictures,recordings,checkpoints,sims}`, `~/.local/state/phonedriver/{manifest.json,logs,...}`, `~/.cache/phonedriver/{tmp,...}`, and runtime `$TMPDIR/phonedriver-501/` with modes 0700/0600. A full Android flow on `emulator-5560` (launch, shell tab, snapshot, record start, taps, text, secret, batch, screen capture, record stop, bug --html, checkpoint save/list/rm, snapshot, daemon stop) exited 0 with 18 testbed PUTB logcat lines; the `hunter2` canary appeared in no file under the roots. Later `phonedriver paths` and compliance rerun showed schema 1 and 0 violations across 22 dirs / 19 files. Raw: `real-default-paths.txt`, `real-default-paths.json`, `real-default-final.json`, `real-default-putb.log`, `final-verification.json`.

Not run: Windows (win-pc/win-ts did not resolve; no Windows host on Tailscale) and Linux container (Docker CLI present but daemon unavailable; Colima stopped, podman absent). The Windows branch (`APPDATA`/`LOCALAPPDATA`/`USERPROFILE`) and Unix branch share the same resolver API and compile for this workspace; only macOS was executed.

## 8. Recommendations and open questions

Recommendation implemented: five XDG-style roots on macOS and Linux, Windows Known Folders on Windows, `PHONEDRIVER_HOME` overriding all five, state-root `manifest.json` with schema 1 / `phonedriver-xdg-v1`, old flat or D1441 layouts refused with a clear message (no migration), runtime root 0700 with no durable data, cache disposable and rebuilt on demand, current retention numbers (traces 7 d, tmp 24 h, recordings 24 h, pictures 256 MiB oldest-session budget, checkpoints/sims explicit).

Open questions for the user:
1. Exact application directory names: recommendation is `phonedriver` on Unix (`$XDG_*_HOME/phonedriver`, `$XDG_RUNTIME_DIR/phonedriver`) and `%APPDATA%\phonedriver` / `%LOCALAPPDATA%\phonedriver` on Windows.
2. Keep state-root `manifest.json` with schema/layout refusal: recommendation keep schema 1 (`phonedriver-xdg-v1`), refuse old flat/D1441 and future schemas with explicit errors; no migration.
3. Retention numbers per root: recommendation keep current traces 7 d, tmp 24 h, recordings 24 h, pictures 256 MiB budget, checkpoints/sims explicit; revisit only if measured disk use demands it.
