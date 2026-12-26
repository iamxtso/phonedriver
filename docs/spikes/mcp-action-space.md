# MCP action space: minimal-parameter prototype, measurements and recommendation

Date: 2026-12-26 (revised after review). Scope: Android emulator `android:emulator-5554` (testbed app `dev.phonedriver.testbed`, API 36, 2560x1600 landscape, density 320), one model (`opencode-go/deepseek-v4.1-flash` via `pi`), live daemon `target/debug/phonedriver 0.2.1`. No production source was changed. The physical Android device (`android:trinket-for-arm64.tailb1a95f.ts.net:5555`) was only read by `adb devices` and daemon `devices`; it was never driven. The other emulator (`emulator-5558`, AVD `tablet_a36`) belonged to another process and was untouched.

This revision starts from the review constraints: MCP schemas must expose only the parameters the model needs (the old `screen` schema had 16 parameters, not 17); the action surface must cover the complete `adb shell input` capability set without the model needing `adb shell`; and the approval boundary is exactly four operations: disabling network, factory reset, system reset/reflash, and reboot or power off. Every other operation, including shell, setting, app management, files, payment/tap/send, has no default human-approval gate. The old approval/high-risk open questions were removed.

All raw evidence and rerunnable scripts are under `docs/spikes/mcp-action-space/` (`raw/` and `scripts/`). The temporary prototype directory `spikes/mcp-slim/` was removed after copying the scripts.

## 1. New observation baseline: slim screen, snapshot and layout

The old three-tool baseline (`raw/baseline/mcp-baseline.jsonl`) measured 3,729 bytes and 871 o200k tokens (`cl100k`: 828): `snapshot` 5 parameters (841 B), `layout` 3 parameters (696 B), `screen` 16 parameters (2,144 B, 510 o200k tokens). The new baseline keeps the same three observation tools but exposes only model-needed parameters:

- `screen`: **3 parameters** `device?`, `annotate?`, `string?` (607 B, 131 o200k tokens). Capture is the default. Passing `string` resolves `#N` labels using the last annotated screenshot recorded internally (no path parameter); the output path is an internal default (`screenshot.png`); annotation tuning and debug output stay CLI/SDK only.
- `snapshot`: **1 parameter** `device?` (361 B, 76 o200k tokens). Full compact text only; `diff`, `interactive`, `within` and `max_lines` stay CLI/SDK.
- `layout`: **1 parameter** `device?` (329 B, 67 o200k tokens). Tree JSON only; `flat` and `full` stay CLI/SDK.

Observation tool list: 3 tools, **1,345 bytes / 292 o200k tokens** (287 `cl100k`), down from 3,729 bytes / 871 tokens (-2,384 B, -579 o200k tokens).

### 1.1 Per-parameter decision for the existing `screen` schema (16 parameters)

Usage counts are from every model run saved in `raw/runs/` (v1, 10 screen calls) and `raw/slim_runs/` (v2, 29 screen calls): 39 calls total. Schema costs are the property's serialized bytes/tokens inside the old 16-parameter schema.

| old `screen` parameter | calls using it | decision | evidence / destination |
|---|---:|---|---|
| `device` | 6 | **keep** | Explicit device selection is required when several devices exist (`raw/slim_direct`: ambiguous error without it, explicit snapshot works). |
| `annotate` | 12 | **keep** | Needed to request numbered `#N` boxes; `screen-coords` slim task succeeded 2/2 with `annotate: true`. |
| `string` | 7 | **keep** | Drives resolve with the remembered annotated screenshot; slim `screen-coords` succeeded 2/2 (full/mid needed extra `command`, `output`, `screenshot`). |
| `command` | 15 | **delete from MCP; infer internally** | Infer resolve when `string` is present, capture otherwise. Slim tasks succeeded without it; CLI/SDK keeps explicit command. Saves 103 B / 23 tokens. |
| `output` | 14 | **delete from MCP; internal default** | Every old prompt-induced use named a path the model never needed; slim captured and resolved with no path (607 B image result). Custom path stays CLI/SDK. Saves 146 B / 30 tokens. |
| `screenshot` | 4 | **delete from MCP; remember internally** | Server tracks the last annotated screenshot path; slim `screen-coords` resolved without passing it. Explicit path stays CLI/SDK. Saves 98 B / 19 tokens. |
| `debug` | 0 | **delete from MCP; CLI/SDK only** | Never used in 39 calls; intermediate detection images are developer material. Saves 154 B / 29 tokens. |
| `edge_thresh_weak` | 0 | **delete from MCP; CLI/SDK only** | Tuning for the vision detector; never used. 109 B / 30 tokens. |
| `edge_thresh_strong` | 0 | **delete from MCP; CLI/SDK only** | Tuning; never used. 112 B / 30 tokens. |
| `min_area` | 0 | **delete from MCP; CLI/SDK only** | Tuning; never used. 102 B / 27 tokens. |
| `min_rect` | 0 | **delete from MCP; CLI/SDK only** | Tuning; never used. 98 B / 24 tokens. |
| `min_round` | 0 | **delete from MCP; CLI/SDK only** | Tuning; never used. 94 B / 24 tokens. |
| `min_nested_area` | 0 | **delete from MCP; CLI/SDK only** | Tuning; never used. 120 B / 30 tokens. |
| `distance` | 0 | **delete from MCP; CLI/SDK only** | Tuning; never used. 144 B / 41 tokens. |
| `features` | 0 | **delete from MCP; CLI/SDK only** | Tuning; never used. 116 B / 28 tokens. |
| `threshold` | 0 | **delete from MCP; CLI/SDK only** | Tuning; never used. 94 B / 20 tokens. |

Measured schema sizes for the three comparison forms:

| screen schema | parameters | tool bytes | tool o200k tokens | total 3-tool list bytes / tokens |
|---|---:|---:|---:|---:|
| `full` (old) | 16 | 2,144 | 510 | 3,729 B / 871 |
| `mid` (workflow params only: device, command, annotate, output, screenshot, string) | 6 | 741 | 164 | 2,326 B / 525 |
| `slim` (new baseline) | 3 | 607 | 131 | 1,345 B / 292 (with slim snapshot/layout) |

Model tasks for `screen` (`raw/slim_runs/base_screen_*`, 2 rounds each, all device-independent screen tasks):

| task | full | mid | slim |
|---|---|---|---|
| `screen-shot` ("take a screenshot") | 2/2, 3,594 / 3,602 tokens, 1 call; model passed `command:"capture"`, `output:"screenshot.png"` | 2/2, 2,796 (1 call) and 3,887 (2 calls; passed invalid `device:"default"` once); passed `command/output` | 2/2, **2,587 / 2,723**, 1 call; arguments `{}` only |
| `screen-coords` ("annotated screenshot, resolve `Point #0`") | 2/2, 6,071 / 6,330 tokens; passed `command`, `output`, `annotate`, `screenshot`, `string` | 2/2, 5,005 / 5,030 tokens; passed `annotate`, `command`, `screenshot`, `string` | 2/2, **4,560 / 4,886** tokens; passed only `annotate:true`, then `string:"Point #0"` |

The slim workflow returned a real resolved value (`Point 1279 95` in the direct probe) and both tasks succeeded without any tuning parameter. Removing `command`, `output` and `screenshot` through internal inference cut another 134 B / 33 tokens versus mid and ~1,400 tokens per 3-turn task versus full.

### 1.2 Audit of `snapshot` and `layout` parameters

| tool | old params | observed usage (164 snapshot calls / 10 layout calls across v1+v2) | decision |
|---|---|---|---|
| `snapshot` | 5 | `device` 13, `diff` 11, `within` 8, `max_lines` 5, `interactive` 0 | Keep only `device`; `diff`/`interactive`/`within`/`max_lines` are CLI/SDK only. Action replies already return a diff; all tested tasks read full screens successfully. Saves 480 B / 114 tokens per list. |
| `layout` | 3 | `flat` 5, `device` 3, `full` 1 | Keep only `device`; `flat` and `full` stay CLI/SDK. On the List screen `flat` returned 4,828 chars versus 4,854 for the default tree (only 26 chars saved), while `full` returned 10,052 chars (used once in exploration). Saves 367 B / 88 tokens per list. |

A/B model test on the unchanged action schema (`raw/slim_runs/generic_slim_obs_full__*` versus `generic_slim__*`, 2 rounds each):

| task | slim snapshot/layout | full snapshot/layout |
|---|---|---|
| `text-plain` | 2/2, 10,108 / 10,283 tokens, 4 turns, 3 calls, 0 errors | 2/2, 10,985 / 11,183 tokens, 4 turns, 3 calls, 0 errors |
| `taps-toggle` | 2/2, 7,577 / 7,588 tokens, 3 turns, 2 calls, 0 errors | 2/2, 8,282 / 8,306 tokens, 3 turns, 2 calls, 0 errors |

The full-parameter observation tools changed no result, turn count or call count and cost +~700-900 tokens per task. They are eliminated as MCP defaults.

## 2. Minimal action schema and complete adb input coverage

The slim `act` tool has **2 top-level parameters** (`device?`, `action`) and a discriminated action union of 14 kinds. Each action has only required fields plus a small number of tested optional fields:

| action | parameters (count, required in bold) | maps to |
|---|---|---|
| `tap` | **target** (1) | input tap, element tap |
| `type` | **text**, into?, secret? (3) | input text, field targeting, secret masking |
| `press` | **key**, hold_ms?, delay_ms?, chord? (4) | input keyevent variants, keycombination, named device keys |
| `swipe` | **from**, **to**, ms? (3) | input swipe with optional duration |
| `drag` | **from**, **to**, ms? (3) | input draganddrop; native daemon drag for default, shell fallback for custom ms |
| `scroll` | **direction**, until? (2) | touch list scroll (daemon Action::Scroll) |
| `wheel` | **axes** (1) | input scroll axis/wheel events |
| `motion` | **event**, **target** (2) | input motionevent down/up/move/cancel |
| `roll` | **dx**, **dy** (2) | input roll (trackball delta) |
| `clear` | **target** (1) | clear text field |
| `set` | **fields** (1 top-level; nested field/value/secret?) | bulk field fill |
| `pinch` | **direction** (1) | daemon pinch |
| `open` | **url** (1) | open link |
| `launch` | **app** (1) | launch app |

`hold_ms` covers both `keyevent --longpress` and `--duration`; `delay_ms` covers `--delay`; `chord` covers `keycombination`; repeated keys in `key` (array) cover `--doubletap`; `key` accepts a single string or array of key names/codes. `timeout_ms`, `role`, `count`, `long`, `select`, `mode`, `submit`, `append`, `distance`, `fast`, `grant`, `restart`, `jump`, `app` (on open), `in`, `max`, `collect`, `at` (pinch and wheel), `persona`, `rows`, and raw `gesture` are not in the MCP action schema; they remain CLI/SDK parameters or are inferred internally.

### 2.1 adb shell input command comparison and E2E evidence

Direct capability probe: `raw/slim_input/adb_baseline.json` (14/14 adb commands verified against testbed `PUTB` logs) and `raw/slim_input/{generic,verbs,hybrid}.json` (19/19 checks each, all three action schemes; raw MCP transcripts `*__mcp.jsonl`).

| adb `input` command / variant | slim action | existing daemon capability | gap and prototype implementation | device-log E2E result |
|---|---|---|---|---|
| `text <string>` | `type` | `Action::Type` native | none; `into`/`secret` retained, `mode/submit/append` CLI/SDK | `text plain=hello` (3/3 schemes) |
| `tap x y` | `tap` target `x,y` | `Action::Tap` native | none | testbed `toggle on=true` at switch ref (3/3) |
| `keyevent` single / arbitrary key/code | `press {key}` | daemon press only named buttons/limited Key enum | arbitrary key names/codes missing; prototype runs `input keyevent` via daemon `shell` fallback | `KEYCODE_B` inserts `b`, key log code 30; `enter` native code 66 |
| `keyevent --longpress` / `--duration` | `press {key, hold_ms}` | missing | shell fallback `input keyevent --duration`; both produce repeat down `rep=1 fl=80` | key-hold logs down, repeat `rep=1 fl=80`, up; 3/3 |
| `keyevent --doubletap` | `press {key:[K,K]}` | missing | array sequence emits two down/up pairs | 2 down + 2 up code 32; 3/3 |
| `keyevent --delay` | `press {key:[A,B], delay_ms}` | missing | shell fallback `--delay` | down codes 32/33 gap 307-316 ms (plus one 937 ms daemon call outlier); 3/3 |
| `keycombination` / `-t duration` | `press {key:[...], chord:true, hold_ms?}` | missing | shell fallback `input keycombination` | Ctrl+A then B replaced `hello` with `b`, down codes 113/29; 3/3 |
| `press` (trackball click) | `press {key:"DPAD_CENTER"}` | adb press emits code 23 flags `0x400`; keyevent emits code 23 flags `0` | keycode/action equivalent, source flag differs; E2E both code 23 down/up | code 23 down/up logged; 3/3 |
| `swipe x1 y1 x2 y2 [duration]` | `swipe {from,to,ms?}` | daemon `Action::Gesture` native path exists; `Action::Swipe` is direction-based | prototype maps coordinates+ms to native `gesture` finger path | 600 ms swipe: 9 touch events, down x=150, up x=450, down→up 600 ms; 3/3 |
| `draganddrop x1 y1 x2 y2 [duration]` | `drag {from,to,ms?}` | daemon `Action::Drag` native (fixed 600/400/300 ms) | default native drag equivalent; custom `ms` falls back to `input draganddrop` | Reorder logs `reorder_pick card=0 at=0`, `reorder_drop card=0 at=1` for default and 800 ms; 3/3; adb baseline identical |
| `motionevent DOWN/UP/MOVE/CANCEL x y` | `motion {event,target}` | daemon raw `Action::Gesture` cannot send isolated/CANCEL events | shell fallback `input motionevent`; raw multi-finger `gesture` remains CLI/SDK | Gestures logs ACTION_DOWN, MOVE, UP, second DOWN, CANCEL; 3/3 |
| `roll dx dy` | `roll {dx,dy}` | missing | shell fallback `input roll`; adb baseline `(10,0)` gives DPAD_RIGHT (22), `(0,10)` DOWN (20), `(-10,0)` LEFT (21), `(0,-10)` UP (19) | 18 key events code 22 for `10,0`, matching baseline; 3/3 |
| `scroll [x y] [--axis ...]` | `wheel {axes}` (1 param) | daemon `Action::Scroll` is touch-drag list scroll, not generic axis event | shell fallback `input scroll --axis ...`; semantic touch `scroll {direction,until?}` retained for lists | `wheel VSCROLL:2` returns ok; identical to adb baseline: no PUTB event and List rows unchanged; 3/3 |
| `input` raw multi-touch / gesture | `gesture` omitted from MCP; daemon `Action::Gesture` stays CLI/SDK | native daemon | not an `adb shell input` command; exposing finger-coordinate arrays was rejected in prior art D18 | not in MCP schema; CLI/SDK only |

Additional slim action E2E checks: list `scroll until Row 40` (5 scroll events, `scroll-row40` 9/9 across schemes), `clear` (`text=""`), `set` (`Ada`), `pinch in` (13 touch events, max 2 pointers), `open` (deep link opened `dialogs` tab), `launch` (launched testbed), each with device logs where applicable.

Gaps to implement in production (the prototype proves behavior via daemon `shell` fallbacks): arbitrary Android key names/codes, keyevent hold/delay/repeat/doubletap, keycombination, motion single events including CANCEL, roll, wheel axes, and custom drag duration. `swipe` and `drag` default can use existing native daemon gesture/drag; adding native agent ops for the gaps is preferred over relying on daemon shell in production.

## 3. Tool-list cost with minimal parameters

Measured in `raw/slim_tools/tools_summary.json` (tiktoken o200k/cl100k; compact JSON response lines):

| config | tools | raw bytes | o200k tokens | cl100k tokens | top-level params per tool |
|---|---:|---:|---:|---:|---|
| old `obs_full` (baseline) | 3 | 3,729 | 871 | 828 | snapshot 5, layout 3, screen 16 |
| new `obs_all_slim` | 3 | 1,345 | 292 | 287 | snapshot 1, layout 1, screen 3 |
| `obs_screen_slim` (snapshot/layout full) | 3 | 2,192 | 492 | 478 | 5, 3, 3 |
| `generic_slim` | 4 | 5,799 | 1,403 | 1,351 | snapshot 1, layout 1, screen 3, act 2 |
| `verbs_slim` | 17 | 7,522 | 1,750 | 1,702 | 3 observation + 14 verb tools: tap 2, type 4, press 5, swipe 4, drag 4, scroll 3, wheel 2, motion 3, roll 3, clear 2, set 2, pinch 2, open 2, launch 2 |
| `hybrid_tap_slim` (act + tap) | 5 | 6,178 | 1,490 | 1,436 | act 2, tap 2 |
| `generic_slim+batch` | 5 | 10,175 | 2,484 | 2,384 | act 2, batch 2 (batch schema repeats action union) |
| `generic_slim+wait` | 5 | 6,185 | 1,492 | 1,436 | wait 3 (device, text, timeout_ms) |
| `generic_slim+devices` | 5 | 5,972 | 1,439 | 1,386 | devices 0 |
| `generic_slim+batch+wait+devices` | 7 | 10,734 | 2,609 | 2,504 | — |
| `verbs_slim+batch+wait+devices` | 20 | 12,457 | 2,956 | 2,855 | — |
| `hybrid_tap_slim+batch+wait+devices` | 8 | 11,113 | 2,696 | 2,589 | — |

The one `act` schema is 4,453 B / 1,111 o200k tokens (2 top-level params; 14 action kinds, each 1-4 fields). The 14 flat verb tools total 5,736 B / 1,318 tokens versus `act` 4,453 / 1,111; plus 14 tool descriptions. The slim action list is smaller than the v1 generic action schema (8,091 B / 1,967 tokens overall because v1 had the huge screen); parameter count per tool drops from snapshot 5/layout 3/screen 16 to 1/1/3.

## 4. E2E model results (v2 slim prototypes)

Method is the same as v1: reset testbed, clear logcat, run `pi --agent-dir <isolated> --no-session --no-builtin-tools --provider opencode-go --model deepseek-v4.1-flash --mode json -p <prompt>` with only the MCP server as a direct tool; success checked from testbed `PUTB` device logs (or tool evidence for screen-only tasks). Raw transcripts/logcat/meta are per run under `raw/slim_runs/`.

### 4.1 Main schemes (3 rounds × 3 tasks = 27 runs, all passed)

| config | success | median tokens | median turns | median wall s | calls | tool errors | param errors |
|---|---:|---:|---:|---:|---:|---:|---:|
| `generic_slim` | 9/9 | **10,211** | 4 | 11.4 | 27 | 0 | 0 |
| `verbs_slim` | 9/9 | 11,925 | 4 | 10.9 | 29 | 0 | 0 |
| `hybrid_tap_slim` | 9/9 | 10,623 | 4 | 11.7 | 38 | 0 | 0 |

Per-task token ranges (turns/calls all identical per task for generic and verbs except scroll exploration):

| task | generic_slim | verbs_slim | hybrid_tap_slim |
|---|---|---|---|
| `taps-toggle` | 7,577 / 7,588 / 7,558 (3 turns, 2 calls) | 9,078-9,162 (3, 2) | 7,856-7,932 (3, 2) |
| `text-plain` | 10,108-10,283 (4, 3) | 11,865-12,132 (4, 3) | 10,570-10,768 (4, 3) |
| `scroll-row40` | 13,914-13,958 (5, 4) | 16,080 / 32,282 / 12,478 (5, 8, 4 turns; 4, 7, 3 calls) | 87,180 / 14,739 / 19,547 (15, 5, 6 turns; 14, 4, 5 calls) |

All three schemes landed every action in the device log and had zero parameter errors in 27 runs. Generic was lowest in all three tasks; verbs adds 3,397 B / 347 tokens of list and ~1,700-2,000 tokens per task for the same success; hybrid adds 379 B / 87 tokens over generic and higher text/toggle tokens, with one scroll outlier (testbed row tap has no visible change, causing extra screen/layout exploration). The hybrid shortcut `tap` was used when available (taps used shortcut in all 6 runs), but did not reduce turns/calls or errors; generic `act` already had zero errors. Per-action params in generic are minimal and the model produced all nested action arguments correctly in E2E, including the new key/swipe/motion/drag forms.

New input model tasks (generic, 1 round each): `key-combo` succeeded (7 turns, 6 calls, 19,270 tokens; Ctrl+A chord then B replaced `hello` with `b`; device logs key codes 113/29/30); `swipe-gesture` succeeded (5 turns, 4 calls, 14,466 tokens; 600 ms, x 150→450); `drag-card` landed on its first call (`reorder_pick card 0` / `reorder_drop card 0 at 1`) and was logged as success, but the model then spent 23 calls/90 s exploring because the Reorder screen has no visible confirmation, so the run hit the timeout. Direct capability probe covers drag 3/3 across schemes.

### 4.2 Optional tools and result contract

| experiment | result |
|---|---|
| `devices` (0 params; +173 B / +36 o200k tokens list) | with tool 2/2 success, 1 call, 4,677 / 4,693 tokens, 4.9-5.5 s; without tool 0/2 success, 1 call, 4,816 / 4,977 tokens, 7.1-7.8 s. Keep. |
| `wait` (3 params: device, text, timeout_ms; +386 B / +89 tokens list) | with tool 2/2 success, 4 turns, 3 calls, 10,370 / 10,473 tokens; without tool 2/2 success, 4 turns, 3 calls, 10,114 / 10,168 tokens. No measured benefit for the 1.5 s Reveal task; omit from default schema for now (remains CLI/SDK). |
| `batch` (2 params; but +4,376 B / +1,081 tokens list because steps embed the action union) | natural prompt: model used `batch` twice in r1 (16,116 tokens) or `act` twice (16,134); explicit prompt: 16,513 / 16,975 tokens; both 4 turns/3 calls/2/2 success. Baseline generic `taps-two`: 10,458 / 10,533 tokens, 4 turns, 3 calls. Reject default batch. |
| all three extras on generic (1 round each) | 3/3 success: 16,970 (taps-two, batch unused), 16,314 (wait-reveal), 7,819 (list-devices); list cost 10,734 B / 2,609 tokens. Not worth the combined schema. |
| adaptive result (`diff` default; `type`/`set` also include full snapshot) | `text-plain`: 7,498 / 7,557 tokens, 3 turns, 2 calls vs generic diff 10,108-10,283 tokens, 4 turns, 3 calls; `taps-toggle`: 7,556 / 7,631 vs 7,558-7,588 (same). Keep adaptive: it pays a snapshot only for field actions whose diff lacks the value and otherwise behaves as diff. |
| result shape reference (v1, unchanged by schema) | `diff` 476 ms / 21 tokens result vs `full` 544 ms / 387 tokens on a switch tap; `full` saved one turn on `text-plain`; empty-observation image only adds a block when no elements/OCR text (synthetic `raw/image_test/`; real PNG 74,954 B / 99,940 base64 chars). Keep image only for `observation.empty`. |

### 4.3 Behavior checks (slim prototypes, all 18/18)

`raw/slim_direct/{generic,verbs,hybrid}__summary.json` (+ raw JSONL): unknown tool/missing arg/stale ref errors and recovery; secret canary absent from reply, transcript, daemon home and logcat (device log only `len`; redacted request length); multi-device without `device` fails safely naming both connected devices (`emulator-5554`, `trinket...`) and explicit device succeeds; wait timeout `-32013` in 0.55-0.60 s; cancellation of long scroll stops after 2 scroll events (no growth after 0.8 s), sends no reply, next snapshot succeeds in 0.61-0.68 s; daemon stop/kill reconnects in 0.85-0.95 s and in-flight call returns `the daemon closed the connection` without retry. Same results as v1, so slim schemas do not change robust handling.

## 5. Recommendation

**Keep in the MCP schema (new minimal baseline):**

- `snapshot`: 1 param `device?`.
- `layout`: 1 param `device?`.
- `screen`: 3 params `device?`, `annotate?`, `string?`; infer command capture/resolve from `string`, keep output path internal (`screenshot.png`), remember the last annotated screenshot for resolve.
- `devices`: 0 params; include because it is the only reliable way to list/select connected devices (2/2 vs 0/2).
- `act`: 2 top-level params `device?`, `action`; action kinds and minimal params:
  - `tap {target}` (1)
  - `type {text, into?, secret?}` (3)
  - `press {key, hold_ms?, delay_ms?, chord?}` (4; key string or array; covers keyevent variants/keycombination/press)
  - `swipe {from, to, ms?}` (3)
  - `drag {from, to, ms?}` (3)
  - `scroll {direction, until?}` (2; touch list scroll)
  - `wheel {axes}` (1)
  - `motion {event, target}` (2)
  - `roll {dx, dy}` (2)
  - `clear {target}` (1), `set {fields}` (1 top-level), `pinch {direction}` (1), `open {url}` (1), `launch {app}` (1)
- Action result: adaptive `diff` by default, add full snapshot only for `type`/`set` (or when the diff cannot confirm state); image only when observation is empty. All errors keep daemon `message+hint+data.screen`; stale refs are never retried; secrets are redacted before any transcript; cancellation sends daemon `cancel` and gates the next request until the cancelled call settles; reconnect never resends an in-flight call.

**Keep only in CLI/SDK (do not put in MCP schemas):**

- `screen`: tuning params `edge_thresh_weak`, `edge_thresh_strong`, `min_area`, `min_rect`, `min_round`, `min_nested_area`, `distance`, `features`, `threshold`, `debug`, plus explicit `command`, `output`, `screenshot` path parameters.
- `snapshot`: `diff`, `interactive`, `within`, `max_lines`; `layout`: `flat`, `full`.
- Action optional fields removed from MCP: `tap` `role/count/long/select`, `type` `mode/submit/append`, `swipe` direction/distance/fast (coordinate swipe is the MCP form), `scroll` `in/max/collect`, `drag`/`launch`/`open` extra flags (`grant/restart/jump/app`), `set` `persona/rows`, `pinch` `at/distance`, raw `gesture` finger paths, `action` `timeout_ms`, and per-call `settle/expect` orders. `batch` and `wait` are not in the default MCP schema based on the measurements above (CLI/SDK only; revisit wait only with a slower real task).
- Inferred internally: `screen` command capture/resolve, output path, last annotated screenshot path; `type` mode default; list `scroll` container (largest scrollable); default device when configured.

**Approval boundary (fixed, not an open question):** Only **four** operations require human confirmation: **disconnecting network, factory reset, system reset/reflash, and reboot/power off**. Nothing else has a default human-approval gate; shell, setting, app management, files, payment/tap/send are not blocked by default. The minimal action schema above does not expose shell/settings/files/app management because they are outside this input-focused action set, not because they need approval; separate tools can be added later without an approval gate.

**Eliminated schemes and evidence:**

- Per-verb slim tools (`verbs_slim`): 17 tools / 7,522 B / 1,750 tokens, 11,925 median tokens in main E2E (vs 10,211 generic), same 9/9 success and 0 param errors; extra flat tools cost more than the single union with no reliability gain.
- Minimal hybrid (`hybrid_tap_slim`, act + tap): 6,178 B / 1,490 tokens, 10,623 median tokens (higher than generic on taps/text plus one scroll outlier), same 9/9; shortcut was used but gave no turn/call/error benefit.
- Full observation schemas (`obs_full`): 3,729 B / 871 tokens vs 1,345 / 292; A/B tasks identical success/turns/calls at +~700-900 tokens per task. Full/mid `screen` also cost more tokens (screen-shot 3,594 vs 2,587; screen-coords 6,071 vs 4,560) and induced model args that slim inferred.
- `batch` (+4,376 B / +1,081 tokens list) and `wait` (+386 B / +89 tokens) rejected by measured benefit; `devices` kept.
- Always-full action results: +68 ms and +366 result tokens on a switch tap vs diff; adaptive is cheaper and adds full only where it saved a turn on fields.
- Always-image: huge payload (100 KB response line); attach only when observation is empty.

## 6. Limits and evidence

- One model (`opencode-go/deepseek-v4.1-flash`), one API-36 2560x1600 testbed emulator; main 3 rounds per scheme, screen/ablation 2 rounds, new input model tasks 1 round each, direct input probe 19 checks per scheme (plus 14 adb baseline). During the long session the original 5554 emulator process stopped; a fresh AVD clone (`slim_a36`) was started on port 5554 and used for remaining runs; all runs are recorded with their per-run transcripts/logs. No physical phone was driven.
- The prototype implements missing adb key/motion/roll/wheel/drag-duration capabilities via the daemon `shell` method (`input ...`) to prove the API surface and device behavior; production should add native agent/daemon ops or accept the shell fallback explicitly. `wheel`/adb `input scroll` produced no observable testbed event on List/Settings in either adb baseline or prototype (both identical); a real app that handles generic scroll axes is still needed to prove visual effect. `roll` produces directional DPAD key events in the baseline/prototype. The `scroll-row40` task has no visible row feedback, causing occasional exploration outliers; direct log verification still passed every run.
- Existing repository checks on the unchanged production tree: `cargo fmt --all -- --check` clean; `FFMPEG_DIR=/tmp/ffmpeg-mac cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test -p phonedriver --lib` 49 passed; `cargo test -p phonedriver-core --lib` 39 passed; `cargo test -p phonedriver --test all -- --skip e2e --skip live --skip android --skip ios` 153 passed, 4 ignored.
- Raw/scripts: `raw/baseline/` (original baseline), `raw/slim_tools_summary.json`, `raw/slim_summary.json` (also merged into `raw/summary.json`), `raw/slim_runs/` (v2 E2E), `raw/slim_input/` (adb baseline + 19 checks/scheme), `raw/slim_direct/`, `raw/slim_tools/`, `raw/result_shape/`, `raw/image_test/`; scripts: `scripts/slim_server.py`, `slim_probe_helpers.py`, `slim_input_probe.py`, `adb_input_baseline.py`, `slim_direct.py`, `run_slim_e2e.py`, `measure_slim_tools.py`, `analyze_slim.py`, plus the v1 scripts.
