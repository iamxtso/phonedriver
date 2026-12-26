# Home layout and unified session manifest spike (scope A + C)

Goal: redesign `$PHONEDRIVER_HOME` so durable state is separated from disposable cache and runtime files after the XDG data/state/cache/runtime pattern, and add one unified manifest/index written by every artifact class and read by every reader, including whole-session replay without the in-memory `why` ring.

All experiments used an isolated `PHONEDRIVER_HOME` under `/tmp/pd-home-spike/`, local API 36 emulator `emulator-5560` (AVD `pdhome_a36`, testbed `dev.phonedriver.testbed`), and the testbed `PUTB` logcat event log. Prototype scripts live in `spikes/home-layout/`; raw outputs are in `docs/spikes/home-layout/raw/`; full throwaway artifacts are in `spikes/home-layout/out/`. No production source, tests, `docs/architecture.md`, `docs/decisions.md` or `docs/reference.md` changed.

## 1. Raw material

### 1.1 Inventory of the real `~/.phonedriver`

`spikes/home-layout/inventory.py ~/.phonedriver docs/spikes/home-layout/raw/inventory-real.json` recorded every path, byte size, mode and age; a copy made while the shared daemon was live (socket skipped by `cp`) is `inventory-real-copy.json`, used as the migration baseline.

| Path/class | Files | Bytes | Ages | Modes |
|---|---:|---:|---|---|
| root `daemon.log`, `human.token` | 2 | 13,204 | `daemon.log` active; token 35.5 h | 0600 |
| `traces/<ulid>.jsonl` | 179 | 821,869 | 0.005 h to 167.6 h, median 101.6 h; 2,468 JSONL lines | 0600 files, dir 0700 |
| `camera/<serial>.{png,boot}` | 10 (5 emulators) | 28,128 | 8.9 h and 292.9 h | 0644 files, dir 0755 |
| `checkpoints/android_c0012171/navi/{meta.json,data/data.tar}` | 2 | 42,115 | 272.6 h | 0644 files, 0755 dirs |
| `run/daemon.lock` (+ live socket) | 1 (+1 socket) | 0 | 0.2 h | 0644 (socket 0600, dir 0700) |
| `tmp/` | 0 | 0 | 27.8 h dir | 0700 |
| **Total copy baseline** | **194** | **905,316** | | 13 files and 5 dirs wider than 0600/0700 |

Notable: `pictures/` does not exist in the real home yet (D1438 is newer). The live inventory snapshot had 195 entries and 900,233 bytes because the shared live daemon appended a trace and grew `daemon.log` during inspection. `checkpoints/.../meta.json`: `{"name":"navi","kind":"app","app":"com.sgmw.navi","app_name":"导航","at_ms":1797316975158,"bytes":41984}`. Camera files are 5,604 B PNGs and 18–36 B boot markers. Permission violations are real: camera and checkpoint files are 0644 and their directories 0755; `run/daemon.lock` is 0644.

### 1.2 One scripted real session: per-action byte delta

`python3 spikes/home-layout/session_delta.py` started a fresh isolated home (`home-session`), cleared testbed logcat, and ran the scripted session against `emulator-5560`. `PUTB` events verified the actions (`tab nochange`, `nochange tap works` three times, `tab text`, `text field password len 7`, `tab nochange`). Per-action net bytes added to the home (added files plus modified-size deltas; hidden manifest rewrites included):

| Step | Total delta B | traces B | pictures B | tmp B | Note |
|---|---:|---:|---:|---:|---|
| `snapshot` | 537 | 537 | 0 | 0 | daemon start creates `daemon.log`, `run/daemon.lock`, `run/daemon.sock`, first trace |
| `shell` tab nochange | 640,934 | 957 | 639,977 | 0 | new session picture dir, first full pair |
| `record start` | 467 | 467 | 0 | 0 | video written outside home to `/tmp/.../session-run.mp4` |
| `tap Works` | 84,480 | 1,027 | 83,453 | 0 | `replace_after` rewrote `000001-after.png` (56,315 to 139,408 B) |
| `tap Works` again | 10,257 | 1,032 | 9,225 | 0 | same file rewritten again; manifest rows 1/2/3 now disagree with file bytes |
| `tap "Do nothing"` (failed) | 287,942 | 959 | 286,983 | 0 | failed action kept both halves; shrink diff |
| `tap Works` | 290,197 | 1,032 | 289,165 | 0 | |
| `shell` tab text | 271,477 | 917 | 270,560 | 0 | |
| `type --secret` | 1,289 | 1,037 | 252 | 0 | manifest row 7 `status:"withheld","withheld":"secret"`, no PNG |
| `shell` tab nochange | 373,172 | 921 | 372,251 | 0 | |
| `record stop` | 421 | 421 | 0 | 0 | video 1,906,227 B, 12.4 s, 203 frames; steps 4 |
| `snapshot` | 527 | 527 | 0 | 0 | |
| `screen capture` | 616 | 616 | 0 | 0 | local file written by CLI; no home tmp copy |
| `bug --html` | 59,488 | 1,453 | 0 | 58,035 | page 7,101,135 B; steps beside it; tmp screenshot 58,035 B |

End state: 2,021,804 B in home after `bug --html`; scripted trace grew from 11,903 B (33 lines) at 23:16 to 48 lines after later checks; the replay manifest froze the 33-line snapshot. Secret canary `hunter2` appears in 0 files under `home-session/` and `raw/`.

### 1.3 Real artifacts read

- Real `pictures/<ulid>/manifest.jsonl` from `/tmp/pd-feature2-home/pictures/01MASB5Z5QV60B3YJRMDC795N0/manifest.jsonl` (5 lines): n1 failed/stored both, n2 shell stored, n3 tap failed, n4 tap stored settled, n5 unchanged `changed:false` with null halves. Scripted session manifest (`docs/spikes/home-layout/raw/session-picture-manifest.jsonl`, 8 lines, 2,805 B): 6 stored, 1 failed, 1 withheld; 14 candidate halves reduce to 10 referenced files. Four rows have stale `bytes` because `replace_after` rewrote a deduped file in place (e.g. row 2 before says 56,315 B, file is 148,270 B).
- Real recording steps (`session-run.mp4.steps.jsonl`, 276 B): 4 lines `{"at":{"x":1280.0,"y":1144.0},"summary":"tapped @e45 \"Works\"","t_ms":818}` etc. Bug steps file (`session-bug.steps`, 1,818 B) is the different `save` step format (params/changed/summary/near/on).
- Bug `--html` output `session-bug.html` (7,101,135 B; JSON data 7,052,798 B; gzip 3,475,679 B): keys `app,build,calls,device,earlier,first_change_area,frames,model,now,now_screen,os,replay,report,requests,script,significant_area,since,steps,video`; 12 calls, 7 steps, video field 3,547,529 B, script 1,818 B, now screen 78,304 B. A second real bug page `/tmp/pd-feature2-bug.html` was 1,304,798 B with 7 calls, 3 steps.
- Why ring limits from `crates/cli/src/daemon/why.rs`: `SPAN=30 s` video/frames/elements, `CALL_SPAN=600 s` call words, `CALLS=1000`, `VIDEO_BYTES=48 MiB`, `FRAMES=4096`, screen elements 30 s except last call. Empirical check after the scripted session crossed 600 s: `bug --md` reported `Not shown: 15 calls on this device before step 1, from 15:16:01 UTC` and `(no step ran. The kept calls only read the screen.)`; it no longer held the Works taps or secret typing (raw `old-window-bug.md`).

## 2. Writer/reader map

Every path under `$PHONEDRIVER_HOME` found in `crates/` (grep of `home.join`, `tmp_file`, `PHONEDRIVER_HOME`, `socket::home`) and the real home. `PHONEDRIVER_HOME` is the full isolation root; when unset the default root is `~/.phonedriver`.

| Path (current) | Writer | Reader | Mode | TTL / cleanup owner |
|---|---|---|---|---|
| `daemon.log`, `daemon.log.1` | `client.rs` `log_path`/`start_daemon` (append stderr), `rotate` at 4 MiB | diagnostics; `doctor` names path | 0600 | rotated to `.1` at >4 MiB; never deleted |
| `human.token` | **no writer/reader in current HEAD** (stale file from earlier build; D1160 historical) | live page historically | 0600 | must stay runtime-only per requirement if restored |
| `run/daemon.sock` | `daemon/socket.rs` `listen` (private dir 0700, socket 0600) | clients `connect` (peer creds + 0700 dir check) | 0600 | rebound/removed on daemon start/exit |
| `run/daemon.lock` | `daemon/socket.rs` `listen` `File::create` + flock | same | default 0644 (observed) | persists 0 B; no cleanup |
| `run/live-<port>.key` | `live/mod.rs` `session_key` private::write | `live` | 0600 | kept across live restart; no cleanup |
| `live-focus-<pid>.html`, `live-focus.html` | `daemon/notify.rs` `LiveLink::write_named` | `notify::candidates/running` | 0600 | own link removed on `live` exit; stale ignored |
| `traces/<ulid>.jsonl`, `traces/<ulid>-<n>.png` | `daemon/trace.rs` `Traces::record/create_new` (private dir/files) | no production reader found (tests parse; prototype reader); screens with trace flag | dir 0700, files 0600 | 7 days on daemon start + every 6 h (`daemon/mod.rs` `prune`/`clean_older_than`); symlinks not followed |
| `pictures/<session-ulid>/{manifest.jsonl,<n>-{before,after}.png}` | `daemon/pictures.rs` worker `write_image`/`write_job`, `replace_after` | `Pictures::attach` for `why` base64; `prune` | dir 0700, files 0600 | 256 MiB per home, oldest dirs by mtime (ULID tie), on start + every job; no TTL; current dir ULID is independent of trace ULID |
| `tmp/<device>/<ulid>.{png,mp4}`; `<path>.steps.jsonl` beside recording | `actor/ops.rs` `tmp_file`, screenshot writes; `actor/live.rs` `Taping::step` appends steps; `farm/bridge.rs`/`daemon/farm.rs` staging | reply paths; clients; `why`; replay | dir 0700, files 0600 | tmp files 24 h on daemon start + every 6 h; steps file lives beside recording (outside home for `-o`), no cleanup beyond path |
| `camera/<serial>.png`, `<serial>.boot` | `daemon/android.rs` launch/`booted` uses `fs::write`; camera feed rewrite | emulator `-camera-back imagefile`, boot marker daemon | 0644 files, 0755 dir (observed bug) | none; cache-like |
| `checkpoints/<device-key>/<name>/{meta.json,data/}` | `daemon/checkpoints.rs` staging `.name.new` + rename; device writes `data/` | list/rm/restore; `doctor` | 0644 files, 0755 dirs (observed bug) | manual `checkpoint rm` only; durable user data |
| `settings-before/<device>.json` | `daemon/originals.rs` temp+rename, private::write | `actor/ops.rs` settings restore | 0600 | removed when empty; durable undo state |
| `demo-before/<device>.json` | `daemon/dressing.rs` temp+rename | `actor/demo.rs`, `doctor` | 0600 | removed by demo off |
| `env-before/<device>.json` | `daemon/envlock.rs` temp+rename | `actor/env.rs`, startup `env_recover` scans dir | 0600 | removed on restore |
| `forks.json` | `daemon/forks.rs` `.json.tmp`+rename `fs::write` | fork list/rm, `android_serials` | default (not present in real home) | entries removed by fork rm |
| `default-device` | `start.rs` `remember` `fs::write` | `start::remembered`, device/daemon | default | removed by clear-default/forget |
| `start-wifi` | `start.rs` `keep_wifi_answer` append (default mode) | `wifi_answer` | default | none |
| `ios-wifi` | `ios/lan.rs` `remember/forget` `fs::write` | `remembered` (daemon/doctor/start) | default | forgotten via `wifi off` |
| `xctest-log-off-<udid>` (root marker) | `ios/device.rs` `keep_xctest_quiet` `fs::write` | `xctest_log`, `marked`, `put_back_xctest_logs` (daemon start/end) | default 0644 | 0 B marker; removed by `put_back_xctest_logs` after restoring Simulator XCTest log |
| `phonedriver.toml` | user-written | `farm/config.rs` finds nearest from cwd upward, then home | user | none; no code writes it |
| `platform-tools/`, `platform-tools.part`, `*.zip.part` | `android/platform_tools.rs` only after explicit yes | adb discovery | binaries exec | replaced on unpack; `.part` removed; no TTL |
| `ddi/<commit12>/` + `.part` | `ios/ddi.rs` only after explicit `--download-ddi` | DDI mount/cache | files | replaces `.part`; no TTL |
| `simio/<hash>/` + `simio.part` | `ios/simio.rs` compile once, removes other hashes | SimIO helper | dirs | no TTL |
| `cmio/<hash>/` + `cmio.part` | `ios/cmio.rs` compile once, removes other hashes | CMIO helper | dirs | no TTL |
| `runner/<hash>[-device]/`, `<udid>.log`, `<udid>.dd`, `<udid>.token` | `ios/runner.rs` builds, logs, derived data, private token | daemon/doctor/runner reuse | logs/dirs | build dir removed before rebuild; old hashes removed; logs/dd no TTL; token in same cache dir is mixed state/cache |
| `sims/<udid>/` | iOS simulator fork set (`keep_forks_in`) via `simctl --set` | `simctl` fork operations | dirs | removed by fork rm/simctl delete; durable fork devices |
| `sessions/<ulid>/manifest.jsonl` (proposed) | prototype only | prototype readers/replay/prune | 0600 / dir 0700 | proposed manifest TTL/quota |
| out-of-home `$XDG_RUNTIME_DIR/phonedriver/daemon.sock` | `socket.rs` when `PHONEDRIVER_HOME` unset and XDG_RUNTIME_DIR set | same socket path resolution | 0700 dir | runtime |
| out-of-home `$TMPDIR/phonedriver-<hash>/daemon.sock` | `socket.rs` short-path fallback if path >100 B | client/daemon | 0700 dir | runtime fallback |
| out-of-home `/tmp/phonedriver-emulator-<port>.log` | `daemon/android.rs` emulator stdout/stderr | doctor/errors | temp | never cleaned by phonedriver |
| project `paths/<app>/<name>.steps` (not home) | `paths.rs`/save | replay | user file | user-owned |

Stale doc note: `docs/architecture.md:330` mentions aliases in `~/.phonedriver/config.toml`, but no crate reads or writes `config.toml`; only `phonedriver.toml` exists in `farm/config.rs`. `human.token` exists in the real home and is required runtime-only by the brief, while current `crates/` contains no writer/reader for it.

## 3. Experiments and measurements

### 3.1 Two layout candidates (`spikes/home-layout/layout_migration.py`)

Candidates:
- **A, full split**: inside `$PHONEDRIVER_HOME`, `data/{traces,pictures,checkpoints,sims,sessions}`, `state/{forks.json,default-device,start-wifi,ios-wifi,settings-before,demo-before,env-before,logs}`, `cache/{tmp,camera,platform-tools,ddi,simio,cmio,runner}`, `runtime/{socket,lock,human.token,live-*}`; `phonedriver.toml` stays at root for user editing.
- **B, single root typed subdirs**: current paths preserved (`traces/`, `pictures/`, `checkpoints/`, `camera/`, `tmp/`, `run/`, state files at root) plus `sessions/<ulid>/manifest.jsonl`.

Results on copies of the real home (194 files, 905,316 B; 179 traces, 2,468 lines), 5 alternating runs:

| Metric | A full split | B single root |
|---|---:|---:|
| Migration time, median of 5 | 0.0366 s (37 ms) | 0.0353 s |
| Files whose path changed | 194 / 194 | 0 / 194 |
| Content hashes unchanged | 194 / 194 | 194 / 194 |
| Old trace paths readable before mapping | 0 / 179 | 179 / 179 |
| Mapped trace paths readable (hash + lines) | 179 / 179 | 179 / 179 |
| Permissions fixed | 13 files + 5 dirs → 0 | 13 files + 5 dirs → 0 |
| Manifest rows imported (`2468` exact) | 2,468 / 2,468 | 2,468 / 2,468 |
| Manifest bytes for old traces | 1,142,632 | 1,130,292 |
| Write latency, 100 ops (2 PNG + manifest + trace) | median 0.189 ms, p95 0.246, max 0.797 | median 0.190 ms, p95 0.254, max 0.435 |
| Disk bytes after identical writes | 7,834,968 | 7,822,628 |
| Cleanup time median (5 alternating, same 40 MB workload) | 7.5 ms (7.4–7.5) | 7.4 ms (7.3–9.5) |
| Bytes freed by cleanup | 20,611,065 | 20,611,065 |

Write latency is not measurably different (median difference 0.001 ms, below 0.2–0.8 ms spread; limiter is page-cache write of ~288 KB/op with no fsync). Cleanup time is not measurably different; both free identical bytes. Layout A costs +12,340 B manifest path prefix bytes (5 bytes × 2,468 rows) on this dataset. A's measurable cost is path migration readability; B keeps every legacy path readable in place.

**Recommendation: A, full split inside `$PHONEDRIVER_HOME`** (`data/state/cache/runtime`). It matches the brief's requirement to separate durable data, durable state, disposable cache and runtime so `cache/` can be wiped or rebuilt without touching data/state; measured write/bytes cost is negligible. Exact names remain an open question. Because A moves every path, pair it with read-old-write-new readers or an explicit migrator (see open questions).

### 3.2 Crash consistency (`spikes/home-layout/crash_spike.py`)

40 real `kill -9` trials: 20 current D1438 protocol (PNG first, append manifest, rewrite `replace_after` by truncate, prune whole dirs) and 20 proposed protocol (temp PNG + fsync + rename, append-only manifest + fsync, append-only revisions to immutable content-addressed files, prune by atomic rename to `.trash`, startup recovery). Stage mix per protocol: 7 after-PNG-before-manifest, 6 during manifest replace, 7 during prune; random kill delay 0–3 ms after each hook. Invariants counted: manifest row without file, file with no manifest row, total over quota.

| Protocol | Raw violations across 20 | After startup cleanup/recovery | Breakdown (post) |
|---|---:|---:|---|
| Current D1438 | 40 | 33 | 7 row-without-file, 26 file-without-row, 0 over-quota after startup prune (7 raw over-quota) |
| Proposed | 27 (20 orphan files + 7 over-quota before recovery) | **0** | 0 / 0 / 0; recovery removed 20 orphans and 14 `.trash` dirs; torn-tail fixture repaired 1 line and dropped 1 row with post 0 |

Current protocol leaves 7 row-without-file cases after prune crash even after `Pictures::new` startup prune because startup prune only removes whole oldest dirs and never repairs rows or orphan files. Proposed leaves zero after startup recovery in all 20/20 trials, including torn trailing manifest line check.

**Recommendation: proposed protocol.** Write immutable PNG blobs, manifest last, append-only rows/revisions, atomic prune via `.trash`, and run mark-and-prune recovery at startup before serving. This also removes the existing stale-bytes bug (manifest bytes disagreeing with mutated `replace_after` file).

### 3.3 Migration rehearsal and mixed-version behavior (`spikes/home-layout/mixed_version.py`)

Rehearsal on a copy of the real home (A and B):
- Before: 194 files / 905,316 B; 179 trace files / 2,468 lines; all 194 content SHA-256 recorded.
- After: all 194/194 content hashes identical at mapped paths; 179/179 trace files parse with exact line counts; unified manifests hold all 2,468 rows with exact row equality; both layouts fixed 13 file + 5 dir permission violations to 0. A legacy paths readable 0/179 (paths moved), mapped paths 179/179; B legacy and mapped both 179/179.
- Migration time median: A 36.6 ms, B 35.3 ms (5 alternating copies).

Mixed-version observation on migrated A copy (`mixed_version.py`):
- Old daemon (current source/binary, old layout) bound `<home>/run/daemon.sock`; new-layout `runtime/daemon.sock` did not exist.
- Old daemon hello/vertices wrote a new trace under `<home>/traces/` (`legacy_trace_files_after: 1`) while `data/traces` stayed 179 and `data/sessions` stayed 179. New-layout readers saw no new session; the old daemon recreated old-layout directories next to migrated data (split-brain).
- A new-version client hello `version: "0.3.0"` got JSON-RPC error `-32010`, `daemon_version: "0.2.1"`, `client: "0.3.0"`, `others: 0`, hint "The CLI restarts the daemon after a version mismatch." The old daemon did not replace itself; `daemon stop` reported it closed the socket but did not exit within 5 s (process exited shortly after; stopped manually).

**Open question for the user: in-place migration vs read-old-write-new**, recommendation below. Evidence shows in-place migration while an old daemon is alive creates split-brain unless the daemon is stopped first or readers fall back to legacy paths.

### 3.4 Index shape (`spikes/home-layout/index_spike.py`)

Built 180 sessions / 2,515 rows from the real copy (179 trace sessions) plus the scripted session (33 trace rows, 8 picture rows, 1 recording row, 4 video-step rows, 1 screenshot row). Session key is the shared ULID; picture dir id is preserved only as a legacy mapping.

- Legacy join fails today: trace session ULID `01MASERKZY2NTZKVETAX1J5XZ7` != pictures dir `01MASERRQM0HHGP948H0R7NJMA`; steps file has no session key; `same_ulid_between_trace_and_pictures: false`. Video steps and pictures could not be joined to traces by a common key.
- Unified manifest join works: same session key yields 33 trace rows, 8 picture rows, 4 video-step rows, 1 recording row, 1 screenshot row; withheld `[7]`, failed `[4]`; 8 trace rows carry picture metadata.
- Size: per-session manifests sum 912,873 B vs global index 934,761 B (global +21,888 B, +2.4% repeating the 26-byte session key per row).
- Load time (Python, JSON parse, 100 reads, 5 alternating rounds): per-session median 0.128 ms (p95 0.154, range 0.124–0.234) vs global scan median 5.584 ms (p95 6.474, range 5.245–6.957): 44× slower. Scaled ×10 global index (24,727 rows, 9,228,108 B) median 57.302 ms (range 54.67–72.31) per session load.
- Browser replay page load for the session older than the why window (age 670 s, 8 pictures, 4 steps; 6 alternating reloads each): in-page render median 22.4 ms session vs 21.2 ms global; navigation→rendered median 161.7 ms vs 166.3 ms; DOMContentLoaded median 180.9 ms vs 183.6 ms; range spans ~140–247 ms (no measurable difference at this scale because decoding/rendering the 10 shared PNG data URIs dominates). Isolated browser JSON parse+filter of embedded data: 0.535 ms (3.41 MB session) vs 2.115 ms (4.33 MB global), 4×.

**Recommendation: per-session `manifest.jsonl` keyed by one shared session ULID** (trace, pictures, recording/steps, screenshots all use that key). It is 44× faster to load, scales with session age rather than total history, deletes/prunes per session without rewriting a global file, and avoids loading unrelated sessions into a report. Global index is rejected.

### 3.5 Cleanup: mtime heuristic vs mark-and-prune (`spikes/home-layout/cleanup_spike.py`)

Workload per run: 10 picture sessions (10 PNGs each, ~13 MB), 3 orphans inside a live session dir, 3 root orphan PNGs, 5 broken manifest rows referencing missing files, 10 expired traces (8 days), 10 expired tmp files (25 h), 5 fresh tmp files, quota 6,291,456 B. 5 alternating fresh-copy runs each.

| | mtime heuristic (current style) | mark-and-prune |
|---|---:|---:|
| Clean time median (5 runs) | 5.9 ms (5.6–6.0) | 13.2 ms (13.0–14.2) |
| Bytes freed | 17,014,369 | 17,459,749 (+445,380) |
| Files without manifest row after | 3 (444,810 B) | 0 |
| Manifest rows without file after | 5 (broken rows in kept newest session) | 0 (repaired 5) |
| Over quota after | **1** (6,291,993 > 6,291,456 B) | 0 |
| Expired files remaining | 0 | 0 |
| Orphans removed | 0 | 6 |

mtime eviction is ~7 ms faster but leaves 3 root-level orphans, 5 broken manifest rows, and keeps files 537 B over quota because it ignores root files and never repairs rows. Mark-and-prune is ~2.2× slower in wall time here (13 ms vs 6 ms) but enforces reachability, quota and TTL with zero violations; cost grows with file count and is still milliseconds.

**Recommendation: mark-and-prune** on startup and periodically: read valid session manifests, drop/repair broken rows, delete unreferenced files, apply class TTLs, then evict oldest sessions (measured by manifest time) with atomic rename-to-trash until one budget holds. Exact TTL/quota numbers remain for the user.

### 3.6 Content addressing vs thumbnail dedupe (`spikes/home-layout/content_collect.py` + analysis)

Real screenshots from the scripted session (`home-session` 10 PNGs, 1,949,061 B) and a controlled 10-shot sequence on `nochange` (`content/shot01..10.png`, 601,792 B; two identical repeats after return to the same screen).

| Metric | Current thumbnail dedupe | Content addressing (SHA-256 blobs) |
|---|---|---|
| Dedupe on scripted manifest halves | 14 candidate halves → 10 files (4 reused, 28.6%) | Stored files all unique (10 hashes); immutable blobs would prevent in-place mutation |
| Dedupe on home-dedupe 8-row session | 10 candidate halves → 5 files (5 reused, 50%) | 5 stored files all unique hashes |
| Controlled 10-shot sequence | simulated same-view matched exact-hash on consecutive pairs; action manifest still reused 5/10 halves across changed rows | 10 frames → 6 unique (40% count), bytes 601,792 → 367,838 (38.9% saved); previous-only exact reuse 3/10 (30%) vs global 6 unique |
| Index size | home-dedupe manifest 2,612 B | action refs 2,639 B + blob index 480 B = 3,119 B (+507 B, +19.4% for this small session); 10-shot blob index 576 B |
| Observed problem | tolerant dedupe reused mutable `000001-after.png` across rows 1/2/3 and `replace_after` rewrote it; 4 manifest byte mismatches; real Works changes hidden | exact blobs are immutable; global hash store recovers returns to earlier screens across the session (shots 9/10 = 1/2) |

Dedupe across all 25 collected PNGs: 21 unique SHA-256 (4 duplicates, all within the screenshot sequence; action pictures 1280×800 vs screenshots 2560×1600 RGBA so no cross-class duplicates among these samples). Exact content addressing costs a small blob-index overhead (64 hex chars + size per blob) and saves more as sessions accumulate; tolerant thumbnail comparison still has a place as a *change gate* to decide whether a pair matters, but must not be used to alias/mutate stored files.

**Recommendation: content-addressed immutable blobs (SHA-256) with per-session manifest refs**, plus keep tolerant comparison only for the "changed" gate. Store before/after as separate immutable files or hash-addressed store; never rewrite a file a manifest row points to.

### 3.7 Replay prototype from manifest (`spikes/home-layout/replay_proto.py`)

Generated `replay-session.html` (3,412,982 B) and `replay-global.html` (4,330,701 B) from the per-session manifest. Page renders session id, age indicator, trace/action/picture counts, video steps with `t_ms`/summaries, action pairs with images, status badges, missing/withheld/unchanged/failed reasons, recording paths/steps count, and trace rows. Opened in `terminal-browser` (Chromium, `file://`), screenshot and DOM snapshot verified: 8 picture rows, 14 images, step summaries for all 4 recorded steps, `withheld: secret (no PNG stored)` visible, stale metadata warning visible on rows 1/2/3. Session age at browser check 811 s (>600 s why window).

Confirmation that old steps come from the manifest, not the ring: at scripted session age 601+ s, `bug --md` printed `(no step ran. The kept calls only read the screen.)` and `Not shown: 15 calls ... from 15:16:01 UTC`; the replay page at age 811 s still showed all 4 steps and 8 picture rows. Load timings are in 3.4; browser screenshots are `docs/spikes/home-layout/raw/replay-session-browser.png` and `replay-session-browser-pairs.png`.

**Recommendation: build replay/inspection on the per-session manifest directly**, not on the why memory ring; a manifest session older than the ring window replays completely.

## 4. Settled recommendations (from experiments)

| Choice | Recommendation | Key numbers |
|---|---|---|
| Layout | A: full `data/state/cache/runtime` split inside `PHONEDRIVER_HOME` | write 0.189 vs 0.190 ms; cleanup 7.5 vs 7.4 ms; +12,340 B manifest path bytes; migration 36.6 ms; all hashes preserved |
| Crash consistency | Immutable blobs, temp+fsync+rename, append-only manifest/revisions, atomic trash prune, startup recovery | current 33 post-startup violations; proposed 0/20 trials after recovery (27 raw before recovery); torn tail repaired |
| Index shape | Per-session `manifest.jsonl` with one shared session ULID | load 0.128 vs 5.584 ms; x10 global 57.3 ms; global +2.4% bytes; legacy join impossible vs unified join 33 tr/8 pic/4 steps |
| Cleanup | Mark-and-prune with reachability, quota, TTL invariants | 13.2 ms vs 5.9 ms; frees 445,380 B more; 0 vs 5 missing-file rows, 3 orphans, over-quota |
| Screenshot storage | Content-addressed SHA-256 immutable blobs; tolerant diff only as change gate | 38.9% bytes saved on 10-shot sequence; 5/10 halves reused by thumbnail dedupe but 4 stale byte mismatches; +480 B blob index for 2,612 B manifest |
| Replay | Manifest-driven whole-session replay page | ring lost 15 calls/steps at >600 s; replay showed 4 steps/8 pairs at 811 s; browser render ~22 ms |
| Migration safety | Do not rely on in-place migration while old daemon can run; prefer read-old-write-new (pending user answer) | mixed version wrote 1 legacy trace, new layout unchanged 179/179 |

## 5. Open questions for you (not decided by experiments)

1. **TTL and quota numbers per artifact class; one global budget vs per-folder budgets.** Recommendation: keep per-class TTLs (current starting points: traces 7 d, tmp 24 h, pictures budget 256 MiB) and enforce one global artifact budget in mark-and-prune instead of per-folder budgets, because the scan already knows total reachable bytes and per-folder budgets cannot account for shared blobs or orphans; exact byte/day numbers are yours to choose.
2. **In-place migration of existing `~/.phonedriver` vs read-old-write-new.** Recommendation: read-old-write-new for one release (new daemon writes new layout; readers fall back read-only to legacy paths; optional explicit `migrate` command), because the mixed-version test showed an old daemon recreated legacy paths beside migrated data and wrote a trace the new layout did not see. If you choose in-place, require an explicit stopped-daemon migration step.
3. **Replay view as a new page/CLI verb or extending `bug --html`.** Recommendation: a separate manifest-driven replay page/CLI verb (e.g. history/replay), leaving `bug --html` for the live incident ring; the old session proves the ring cannot back whole-session replay. Naming is open.
4. **Exact directory names and whether the root keeps `PHONEDRIVER_HOME` semantics.** Recommendation: keep `PHONEDRIVER_HOME` as the single isolation root and its existing override semantics; use `data/`, `state/`, `cache/`, `runtime/` inside it; keep `phonedriver.toml` at root as user-editable config. Exact names are yours; `PHONEDRIVER_SOCKET` and short-socket fallback behavior stay as documented.
5. **CLI surface names (`clean`, `usage`, `history`) and whether any MCP tool changes.** Recommendation: no new MCP tool (default none); CLI verbs `clean`, `usage`, `history` are reasonable names; final naming and whether replay is exposed over CLI only are yours. MCP stays read/observe tools unchanged.

## 6. Constraints held

- 0700 dirs / 0600 files in migration prototypes (fixed 13 real files and 5 real dirs; executable helpers keep owner exec bit).
- `human.token` maps to runtime (`runtime/human.token` in A; `run/` equivalent in B if kept); noted that current HEAD has no code writer/reader, real home file is stale from an earlier build.
- Secrets: `hunter2` absent from all home artifacts and raw pages; `--secret` produced `status:"withheld","withheld":"secret"` with no PNG; D105 pixel non-redaction page note retained.
- `PHONEDRIVER_HOME` remains full isolation; default `~/.phonedriver` only when unset; `XDG_RUNTIME_DIR` socket override only when `PHONEDRIVER_HOME` is unset (as current code).
- Daemon/CLI trace/picture switch behavior kept as D1438 (daemon keeps options from start; no switch semantics changed in prototype; pictures default on, secret withheld).
- No tests added (AGENTS.md four-question gate not met; experiments are the evidence). No production source edited. `docs/architecture.md`, `docs/decisions.md`, `docs/reference.md` untouched. Spikes kept in `spikes/home-layout/`.

## 7. Evidence index

Raw under `docs/spikes/home-layout/raw/`: `inventory-real*.json`, `session-delta.json`, `session-putb.log`, `session-picture-manifest.jsonl`, `session-run.mp4.steps.jsonl`, `session-bug.steps`, `session-bug-meta.json`, `session-trace-live.jsonl`, `session-unified-manifest.jsonl`, `old-window-bug.md`, `layout-migration.json`, `mixed-version.json`, `index.json`, `cleanup.json`, `crash.json`, `content.json`, `replay-pages.json`, `replay-browser-timing.json`, `replay-parse-timing.json`, `replay-browser-eval.txt`, `replay-session-snapshot.txt`, `replay-session-browser*.png`. Full artifacts under `spikes/home-layout/out/` (`session-bug.html`, `session-run.mp4`, steps, screenshot). Prototype scripts under `spikes/home-layout/`: `inventory.py`, `common.py`, `session_delta.py`, `layout_migration.py`, `mixed_version.py`, `index_spike.py`, `cleanup_spike.py`, `crash_spike.py`, `content_collect.py`, `replay_proto.py`. Commands and measured outputs are logged in `progress.md`.
