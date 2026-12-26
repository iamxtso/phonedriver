# Merging `layout` into `snapshot`: schema, read path, and MCP surface (2026-12-26)

Experiment only: no production source changed. Prototype scripts live in `scripts/`; raw captures and runs live in `raw/`. Temporary prototype `spikes/layout-merge-proto/` was deleted after copying the scripts here.

## Verdict

- **Canonical model:** one `snapshot` observation as the source of truth: snapshot header/text/settle metadata plus a flat `elements` array with optional `windows` and optional full/non-rendered nodes. Legacy `layout` JSON is a pure projection (`default/full`, `flat/nested`) from it, not a second source of truth.
- **Schema shape:** the smaller unified element schema in this prototype carried both audiences on every captured screen: 13/13 exact `snapshot` projections, 13/13 exact `layout --full` projections, and `layout --flat` is derived from nested children. It was 194,923 bytes / 55,482 o200k tokens over 13 screens, 23.1% smaller in bytes (26.6% in o200k tokens) than keeping `layout_full` and `snapshot` JSON side by side (253,451 bytes / 75,620 tokens). It is still heavier than `layout_full` alone (176,468 bytes) because it also carries snapshot text/header/elements; do not emit the full-tree canonical form as the default MCP reply.
- **Read path:** keep compact text `snapshot` as the agent default and make the snapshot settle read the canonical observation. `layout`'s Android UI-idle read is a second timing policy with a hard failure: on a continuously busy screen it waited 5,112 ms and returned an error in 3/3 runs, while `snapshot` returned in 142.9 ms with `loading: true` and `layout --no-idle` returned 22 nodes in 196.1 ms. On a running Flash animation `snapshot` waited 2,025 ms and reported `settled:false` + `still_changing` 4/4 times, while `layout` returned after 378 ms without any settled/still-moving state. Snapshot's settle path is the truthful one for agents; a no-idle/machine read is the fast tree-only path.
- **MCP recommendation (product choice still open):** retaining `layout` as a compatibility alias costs +586 bytes / +120 o200k tokens in `tools/list` (6,228 vs 5,642 bytes) and was the only surface that answered the resource-id task without thrashing (2/2 success, 10.5k tokens, 3 turns) while old `layout` calls still succeed. Deleting it is smallest and fine for pure action tasks, but 0/2 on the layout-id task with 2/2 120 s timeouts and 27/25 tool errors after the model tried to discover an id through failed actions. Returning `snapshot --json` as the only observation is expensive for normal action tasks (2.2x-4x agent tokens; JSON replies 13,870 bytes / 4,235 o200k vs compact text 1,144 bytes / 444 tokens). Keep compact text as the default; keep an alias or another narrow JSON path unless the user accepts losing layout-field queries in MCP. See “Decisions left to the user” at the end.

## Screen coverage

Device: `android:emulator-5562` (AVD `lm_a36`, Android API 36, 2560x1600, density 320). All captures are live CLI outputs from `target/debug/phonedriver`; screenshots were inspected in `raw/screens_contact.png`.

| Screen | Snapshot elements | Layout default nodes | Layout full nodes | Windows | Window types | Snapshot-only extras | `flat` nested equality (default/full) | Projection diff |
|---|---:|---:|---:|---:|---|---:|---|---|
| `normal_testbed` (Taps) | 41 | 45 | 94 | 2 | APPLICATION, SYSTEM | 0 | true/true | 0 |
| `normal_settings` (Settings) | 11 | 33 | 169 | 2 | APPLICATION, SYSTEM | 0 | true/true | 1 live signal-text cell in default/flat |
| `system_shade` (notification shade) | 28 | 52 | 191 | 1 | SYSTEM | 0 | true/true | 0 |
| `multi_dialog` (app delete dialog) | 4 | 9 | 42 | 2 | APPLICATION, SYSTEM | 0 | true/true | 0 |
| `multi_ime` (keyboard open) | 21 | 83 | 247 | 3 | APPLICATION, INPUT_METHOD, SYSTEM | 1 (under-keyboard Send) | true/true | 0 |
| `system_dialog_permission` (contacts permission) | 21 | 10 | 39 | 2 | APPLICATION, SYSTEM | 18 (underlying testbed app) | true/true | 0 |
| `hidden_wait` (Loading/Reveal/Hide) | 19 | 23 | 66 | 2 | APPLICATION, SYSTEM | 0 | true/true | 0 |
| `long_list` (Row 0..N) | 29 | 33 | 75 | 2 | APPLICATION, SYSTEM | 0 | true/true | 0 |
| `ocr_webopaque` (opaque WebView) | 23 | 21 | 63 | 2 | APPLICATION, SYSTEM | 6 OCR labels | true/true | 0 |
| `empty_off` (screen off) | 0 | 4 | 26 | 2 | APPLICATION, SYSTEM | 0 | true/true | 0 |
| `empty_hollow` (empty app shell) | 16 | 20 | 64 | 3 | APPLICATION, SYSTEM | 0 | true/true | 0 |
| `moving_busy` (continuous spinner) | 19 | 22 | 66 | 2 | APPLICATION, SYSTEM | 1 (Spinning bounds changed between live reads) | false/false (live drift) | 5 live cells default/flat, 3 flat/full |
| `moving_flash` (2 s Flash animation) | 21 | 25 | 70 | 2 | APPLICATION, SYSTEM | 0 | true/true | 0 |

Totals over 13 screens: snapshot 253 elements; layout default 380 nodes; layout full 1,212 nodes (293 `hidden:true`, 49 `off-screen:true`, 0 `disabled:true` observed); canonical 1,238 elements (1,212 layout nodes + 26 snapshot extras; 25 stable extras plus the `moving_busy` live-bounds case). The `normal_settings` and `moving_busy` nonzero projection diffs are values changing between separate sequential CLI commands (signal bars/clock/spinner text and bounds), not schema fields: `layout --full` and `snapshot` projections were exact on 13/13.

## `layout --flat` is derived

`layout --flat` content equals recursive flattening of nested `content` (fields except `children`) for every stable capture, both default and `--full`; all window metadata stays identical. `moving_busy` differs only because the spinner moved between the sequential captures. Flat should be a projection flag, not an independently stored model.

## Schema comparison and projection diff

### Field consumers found in the repository

- `bench/src/eval.rs` (`layout()` and `testbed_ready`) walks legacy windows: `package`, `content`, recursive `children`; `check` also reads the CLI `layout` text for substring checks.
- SDK plan/result code passes `layout` with `flat/full/no_idle`: `packaging/sdk-ts/src/{plan.ts,phone.ts,generated.ts}`, `packaging/sdk-py/phonedriver/{_plan.py,phone.py,_generated.py}`, generated from `packaging/sdk/{verbs.json,wire.json}` (`wire.json` has a `layout` send vector; `verbs.json` documents the Android CLI shape).
- Production MCP and its test: `crates/cli/src/mcp.rs` exposes `snapshot, layout, screen`; `crates/cli/tests/network.rs` asserts `"name":"layout"` and calls it with `{}`.
- Android/iOS e2e helper: `crates/cli/tests/e2e_ios.rs` uses `layout --no-idle` as a read-through-runner check; only asserts success.
- Root `SKILL.md` documents the Android CLI `layout` JSON vocabulary (`resource-id`, `content-desc`, `interactions`, `state`, `bounds`, `center`, `off-screen`, `hidden`, `disabled`) — a user-facing consumer; do not silently break its contract.
- `docs/reference.md` lines 325-331 and D1433 specify the legacy array-of-windows contract and MCP argument surface.
- Core fixtures (`crates/core/tests/fixtures/android/*.json`) are raw agent-tree JSON (`windows`/`nodes` with `p/w/cls/b/f/n/id/text/desc/sd/rd/a/coll`), consumed by `RawTree::from_android_json` in `crates/core/src/raw.rs`, `crates/android/src/{map,treecache}.rs`, and `crates/core/src/render.rs`. The unified schema experiment did not change the raw device format.

### Legacy layout-only fields not recoverable from snapshot Observation

Across all 1,212 full nodes: `class` 1,212 occurrences; `resource-id` 693; separate `text` 408 and `content-desc` 125; `interactions` 390; legacy `state` 6; `hidden` 293; `off-screen` 49; `children` 590; window metadata (`window-title`, `package`, `type`, `layer`, `bounds`, `active`, `focused`) on every window; `center` 918 and legacy `bounds` 918 are derivable from snapshot bounds; `disabled` had no live example but is part of the documented schema. Snapshot `id` differs from legacy resource-id on one matched node (a container inherited a child id); snapshot `label` collapsed separate text/desc and differed from raw fallback in 20 of 209 matched elements; snapshot `actions` uses a different vocabulary (`TAP/LONG_PRESS/EDIT/SCROLL_*` vs `FOCUSABLE/CHECKABLE/PASSWORD/...`). Snapshot cannot represent full hidden/off-screen nodes (293 + 49 occurrences) or nodes pruned from the rendered view.

### Snapshot-only fields not recoverable from layout JSON

Top level: `header` (device/OS/density/orientation/screen, app, keyboard, alerts, secure_hidden, settle), `text`, `kind`, `changed`, `settled`, `settle_ms`, `loading`, optional `still_changing`/`empty`. Elements: `ref`, `role`, rendered `label/value/hint`, `actions`, `collection`, `position`, `source`, rendered `children` indices, snapshot state flags (`ENABLED`, `CHECKABLE`, `FOCUSED`, `PASSWORD`, `BELOW_MAX`, ...). Layout also misses 25 stable snapshot elements that do not exist in its window set: 18 underlying testbed elements under the permission dialog, 6 OCR elements on the opaque WebView, and 1 under-keyboard Send element. Rendered pruning also differs: Settings has 11 snapshot elements vs 29 app nodes in layout default; the shade has 28 vs 52 total nodes.

### Smaller unified prototype

Prototype construction (`scripts/schema_diff.py`):
- Top level keeps snapshot fields (`header, text, kind, changed, settled, settle_ms, loading`, optional `still_changing/empty`), plus `windows` and flat `elements`.
- Windows: `{type, layer, package?, title? (omitted when empty), active?, focused?, bounds:[x,y,w,h], roots:[element indices]}`.
- Elements: one flat indexed array. Rendered snapshot elements lead the array in snapshot order (so their indices are snapshot array indices); unrendered layout nodes follow. Layout nodes carry `window, class, id, text, desc, bounds:[x,y,w,h], interactions, state(tokens), hidden/offscreen/disabled?, children(indices)` plus rendered `ref, role, label?, value?, hint?, actions?, collection?, position?, source?`; snapshot-only extras have no window/class and store their snapshot fields. `label` is omitted when null and recovered from desc/text/role rules in the projector; `state` is omitted for the default `ENABLED` case; `sid` carries the one differing snapshot id; `source` defaults to `tree`.
- Geometry is stored once as `[x,y,w,h]`; legacy `center` and `[left,top][right,bottom]` strings and snapshot `{x,y,w,h}` objects are derived. Legacy interactions/state lists and snapshot action strings stay separate where the vocabularies differ. Raw tree `children` are canonical indices; snapshot rendered children are derived as the nearest rendered descendants (sorted by snapshot order), which matched every captured screen once snapshot-only extras were excluded.

Projection results:
- `canonical -> layout --full`: 0 schema diffs on 13/13 screens; `canonical -> snapshot`: 0 diffs on 13/13.
- `canonical -> layout default/flat`: 0 diffs on 11/13; the two exceptions are the live-drift cells above (`normal_settings` signal text, `moving_busy` clock/spinner bounds/text).
- `canonical -> layout` drops snapshot-only extras (25 stable) because legacy layout has no window/node for them; that is a schema/read-coverage boundary, documented above.

Payload sizes (compact JSON, 13 screens; `canonical` is the full-tree superset):

| Representation | Bytes total | o200k tokens total | Mean bytes/screen |
|---|---:|---:|---:|
| `snapshot --json` | 76,684 | 25,579 | 5,899 |
| `layout` default | 68,949 | 20,251 | 5,304 |
| `layout --full` | 176,468 | 50,001 | 13,574 |
| unified canonical (full) | 194,923 | 55,482 | 14,994 |
| naive `{layout_full, snapshot}` union | 253,451 | 75,620 | 19,496 |

The unified prototype saves 58,528 bytes / 20,138 o200k tokens (23.1% / 26.6%) over the naive union. Compare the default agent reply separately: compact snapshot text on Taps is 1,144 bytes / 444 o200k tokens, whereas snapshot JSON is 13,870 bytes / 4,235 o200k tokens (12.1x bytes, 9.5x tokens). Full canonical should be a requested view, not the default MCP payload.

## Read path: settle vs Android UI-idle

Timings are milliseconds from `raw/timing_summary.json` (warm calls; first-call warmups separately recorded). `layout` uses fixed 5,000 ms `waitForIdle`; `layout --no-idle` skips it; `snapshot` uses the daemon settle path with configurable `--timeout` and reports `settled/settle_ms/loading/still_changing`.

| Screen | `snapshot --json` | `layout` | `layout --no-idle` | Behavior difference |
|---|---:|---:|---:|---|
| `normal_testbed` (Taps) | 16.2 ms, 41 els | 18.6 ms, 45 nodes | 18.6 ms, 45 nodes | Same stable read; layout includes 4 system-bar nodes |
| `normal_settings` | 22.1 ms, 11 els | 25.5 ms, 33 nodes | 27.7 ms, 33 nodes | Same stable read; snapshot prunes/merges rows |
| `ocr_webopaque` | 188.1 ms warm (cold warmup 1,573.8 ms), 23 els | 16.1 ms, 21 nodes | 15.9 ms, 21 nodes | Snapshot runs OCR (+6 elements); layout never does |
| `moving_busy` (continuous animation) | 142.9 ms, 19 els, `loading:true` | 5,112.3 ms, error 3/3 | 196.1 ms, 22 nodes | `layout` UI-idle hard-fails after 5 s; snapshot returns partial state with flag; snapshot `--timeout 300` also ~141 ms here |
| `moving_flash` (tap then 150 ms delay) | 2,025.2 ms, 21 els, `settled:false`, `still_changing` 4/4 | 378.1 ms, 25 nodes, no state flags | 33.5 ms, 25 nodes | Snapshot waits out/annotates animation; layout UI-idle returns mid-animation without a settled signal; no-idle is immediate; `snapshot --no-settle` 38.5 ms |

Read-path recommendation:
1. Keep `snapshot`'s settle read as the canonical observation, including `settled/settle_ms/loading/still_changing`; its timeout is configurable and it returns usable trees on busy screens.
2. Use `no-idle` for explicit "give me the tree now" machine reads, and surface `settled/loading` when using settle so an animated read is not mistaken for a stable screen.
3. `layout` should not remain a second semantics-defining read path; it should be a projection of the canonical observation (with `--no-idle` or equivalent explicit non-wait mode) so machine consumers do not hit the 5 s hard failure on animating screens.
4. Keep OCR opt-in as it is for layout (snapshot adds ~170 ms warm / ~1.6 s first call on the opaque WebView); don't run OCR for a raw-tree projection.

## MCP surface measurement

The three prototype servers share `snapshot`/`screen`/`act`/`devices`; only the observation surface differs:
- `delete_layout`: 4 tools, compact text `snapshot`; `layout` absent.
- `alias`: `delete_layout` + deprecated `layout` alias (`device`, `flat`, `full`) returning legacy layout JSON.
- `snapshot_json`: 4 tools, `snapshot` returns compact `snapshot --json` Observation JSON; `layout` absent.

Tools/list (`raw/mcp_schemes/summary.json`, 2025-06-18 MCP initialize + tools/list):

| Scheme | Tools | tools/list bytes | o200k tokens | cl100k tokens | observation-only subset bytes / o200k |
|---|---:|---:|---:|---:|---:|
| `delete_layout` | 4 | 5,642 | 1,372 | 1,319 | 363 / 78 |
| `alias` | 5 | 6,228 | 1,492 | 1,436 | 949 / 198 |
| `snapshot_json` | 4 | 5,656 | 1,376 | 1,323 | 377 / 82 |

The alias adds 586 B / 120 o200k tokens (the layout tool alone is 585 B / 120 tokens; `snapshot` is 361 B / 76; `act` dominates at 4,453 B / 1,111). Direct calls:

| Scheme | `snapshot {}` | `layout {}` | `layout {flat:true}` | `unknown_tool` |
|---|---|---|---|---|
| `delete_layout` | text 1,144 B / 444 o200k | error 159 B / 45 o200k, `unknown_tool` | error 159 B / 45 | error |
| `alias` | text 1,144 B / 444 | success 9,199 B / 2,682 o200k | success 9,184 B / 2,679 | error |
| `snapshot_json` | JSON 13,870 B / 4,235 o200k | error 159 B / 45 | error 159 B / 45 | error |

Agent A/B (deepseek-v4.1-flash, 2 rounds per cell, raw transcripts in `raw/mcp_schemes/runs/`):

| Scheme / task | Success | Turns | Tool calls | Tool errors | Total tokens (runs) | Wall s | Notes |
|---|---|---|---:|---:|---:|---:|---|
| delete / taps-toggle | 2/2 | 3,3 | 2,2 | 0,0 | 7,489 / 7,413 | 7.6 / 8.8 | pure action works with text snapshot |
| alias / taps-toggle | 2/2 | 4,3 | 3,2 | 0,0 | 11,191 / 7,901 | 11.0 / 7.7 | within noise |
| json / taps-toggle | 2/2 | 3,3 | 2,2 | 0,0 | 15,117 / 15,163 | 7.1 / 8.0 | ~2x tokens from JSON replies |
| delete / scroll-row40 | 2/2 | 6,5 | 5,4 | 0,0 | 18,254 / 13,772 | 18.0 / 9.7 | |
| alias / scroll-row40 | 2/2 | 5,8 | 4,8 | 0,0 | 14,089 / 31,310 | 17.5 / 31.3 | stochastic extra screenshot/tap verification in r2 |
| json / scroll-row40 | 2/2 | 8,8 | 7,7 | 0,0 | 59,927 / 59,107 | 30.0 / 27.1 | ~3.4x tokens vs delete |
| delete / layout-id | **0/2** | 22,17 | 31,32 | 27,25 | 157,470 / 124,970 | 120 / 120 (timeout) | model guessed ids via failing `act`/`clear` calls |
| alias / layout-id | **2/2** | 3,3 | 2,2 | 0,0 | 10,467 / 10,469 | 9.4 / 8.3 | snapshot + layout |
| json / layout-id | **2/2** | 2,2 | 1,1 | 0,0 | 8,585 / 8,565 | 5.7 / 6.3 | one JSON snapshot |

`layout-id` asks for the resource id of the Dark theme switch (`dev.phonedriver.testbed:id/toggle`); text snapshot does not carry ids. The delete failure is a capability gap, not a parameter-schema error: the model spent both runs calling guessed `#id` targets through `act` instead of stopping. For normal action tasks, alias and delete are close (n=2, high stochastic variance on scroll); JSON-only doubles tokens on taps and roughly triples them on scrolling, while also lowering success no more than other schemes. These numbers are from one model and two runs per cell; treat small differences as noise.

## Migration steps (if the user approves implementation)

1. **Decide the four product choices below** (external contract break, alias retention, MCP full/hidden exposure, release communication).
2. Add the canonical observation type and two pure projections: `to_legacy_layout(flat, full)` and snapshot render/JSON. Freeze the 13-screen corpus in `raw/screens/` as the regression set and keep `scripts/schema_diff.py` green (0 schema diffs for full/snapshot; 0 for default/flat on stable screens).
3. Move `snapshot` and `layout` onto one read path: snapshot settle observation is canonical; `layout --no-idle` (or canonical no-wait) reads the tree without the UI-idle hard failure. Keep OCR out of the layout projection. Keep `--flat` and `--full` as projection options.
4. Update MCP per the chosen scheme: either delete `layout` (and update `tools/list` assertions/docs), or keep it as a thin compatibility alias over the canonical projection; keep snapshot text default; do not make JSON the only observation without updating prompts/tests.
5. Regenerate/update SDK specs and result handling (`verbs.json`, `wire.json`, generated TS/PY) and the bench consumer `bench/src/eval.rs` if the CLI `layout` shape changes.
6. Update `docs/reference.md`, `docs/architecture.md`, `docs/decisions.md` (new decision superseding D1433's surface if chosen), `SKILL.md` if its Android CLI contract changes, and `progress.md`; delete compatibility/dead code in the same wave once chosen.

## Affected files and tests

Likely affected files if implemented: `crates/cli/src/layout.rs`, `crates/cli/src/wire.rs`, `crates/cli/src/daemon/actor/{views.rs,observe.rs}`, `crates/cli/src/commands/{look.rs,verbs.rs,verb_fields.rs,cli.rs}`, `crates/cli/src/mcp.rs`; conditional core types in `crates/core/src/{element.rs,render.rs}` if the unified observation moves into core; `packaging/sdk-ts/src/{plan.ts,phone.ts,results.ts,generated.ts}`, `packaging/sdk-py/phonedriver/{_plan.py,phone.py,_results.py,_generated.py}`, `packaging/sdk/{verbs.json,wire.json}`; `bench/src/eval.rs`; docs `docs/reference.md`, `docs/architecture.md`, `docs/decisions.md`, `SKILL.md`, `progress.md`.

Test checklist (existing first; follow AGENTS.md "no test by default"):
- `crates/cli/src/layout.rs` unit tests (`hidden_nodes_drop_from_the_default_tree_and_stay_in_the_full_one`, etc.): update to exercise canonical -> legacy projection once that converter exists.
- `crates/cli/tests/network.rs`: MCP `tools/list` and `layout` call assertions must match the chosen MCP surface (delete vs alias).
- `crates/cli/tests/e2e_ios.rs`: `layout --no-idle` read-through-runner checks if CLI layout remains as alias.
- SDK generation/vector checks: `packaging/sdk/wire.json` layout send vector and `packaging/sdk/verbs.json` + generated TS/PY if layout verb/result contract changes.
- Core fixture tests that parse raw agent JSON (`RawTree::from_android_json` tests in `crates/core/src/{raw,render}.rs`, `crates/android/src/{map,treecache}.rs` using `crates/core/tests/fixtures/android/*.json`): must remain green; no raw-format change is proposed.
- `bench/src/eval.rs` consumer check / eval smoke if CLI layout shape changes.
- No new unit tests are proposed for the spike itself; the prototype proves behavior via `scripts/schema_diff.py` raw output. If an implementation lands, add only a contract/recorded-format test if it meets AGENTS.md gates (e.g., canonical->legacy projection over recorded real fixtures), not per-function tests.

## Limits

- Only Android API 36 emulator (`lm_a36`, `emulator-5562`) and the testbed's 13 screens; no iOS Simulator layout/layout-JSON corpus and no physical devices were touched.
- Captures were sequential CLI commands, so live clock/signal/spinner values drift between commands (`normal_settings`, `moving_busy`); the projection diff lists those cells explicitly. `moving_busy` full tree was captured with `--full --no-idle` after the default layout timeout.
- MCP agent A/B used one model (deepseek-v4.1-flash), 2 rounds per cell, 3 tasks, and `layout-id` is intentionally a layout-field-specific task that makes the delete-scheme failure visible. Treat token/wall deltas as directional.
- Timings are warm medians on one emulator; first-call warmups are recorded separately (`ocr_webopaque` cold 1,573.8 ms vs warm 188.1 ms; `normal_testbed` cold 558.8 ms vs warm 16.2 ms). Flash timing used an external `adb shell input tap` plus 150 ms before the measured call; real daemon actions carry their own settle tracking.
- Production code, tests, `docs/architecture.md`, `docs/decisions.md`, and `docs/reference.md` were not edited for this spike.

## Decisions left to the user (not made here)

1. **External contract break:** allow changing the public `layout` CLI/SDK JSON shape (and docs/SKILL contract), or require byte-compatible legacy `layout` projection? Evidence: 0-loss projection is possible; consumers include bench/eval, SDK layout verbs, tests, and SKILL.md.
2. **Retain compatibility alias:** keep `layout` as a deprecated alias (CLI/SDK and/or MCP) during migration, or remove it immediately? Evidence: MCP alias costs +586 B / +120 tokens in `tools/list`, answers layout-id 2/2; delete times out on layout-id 0/2.
3. **MCP full/hidden exposure:** expose `full`/hidden nodes in canonical `snapshot --json`/MCP, or keep full/hidden CLI/SDK-only? Evidence: full canonical payload 194,923 B / 55,482 o200k tokens vs snapshot JSON 76,684 B / 25,579; full nodes are 293 hidden + 49 off-screen occurrences; snapshot settle already returns busy/loading state without them.
4. **Release communication:** which release/version and migration note announces any layout contract or MCP surface change? Not decided by this experiment.

## Evidence index

- `raw/screens/<screen>/{snapshot_json,snapshot_text,layout,layout_flat,layout_full,layout_flat_full,layout_no_idle,layout_flat_no_idle,snapshot_no_settle_json}.out`, `meta.json`, `screen.png`
- `raw/screens_contact.png`, `raw/schema_diff.json`, `raw/timing_results.json`, `raw/timing_summary.json`
- `raw/mcp_schemes/{summary.json,tools.json,agent_summary.json,runs_summary.jsonl,direct__*,runs/}`
- `scripts/{capture_screens.py,schema_diff.py,settle_probe.py,measure_mcp_schemes.py,run_mcp_schemes_eval.py,mcp_schemes_server.py}`
