# MCP copy context-budget experiment and recommendation

Date: 2026-12-27. Scope: live `phonedriver mcp` from the current worktree (`0.2.1`), 4 tools (`snapshot`, `screen`, `act`, `devices`), 8 `act` actions. The worktree already had uncommitted changes; the experiment itself changed no production file. **Applied:** C_concise_copy was applied to `crates/cli/src/mcp.rs` after user confirmation; verification is in `raw/applied_c_check.json` and `progress.md`. Raw data and rerunnable scripts are under `docs/spikes/mcp-copy/`.

## 1. Question and recommendation

Question: how much of the MCP text sent to a client is necessary, and can shorter copy reduce model context without changing the schema, tool behavior, success rate or action selection?

Recommendation: **C_concise_copy**, a 250-character server `instructions` plus concise descriptions for the existing 46 tool/schema fields. Schema types, enums, required fields, additionalProperties, titles, annotations, parameters and action order stay byte-for-byte identical except for `description`.

Observed result: C reduces `tools/list` from 7,419 to 6,373 bytes (-14.1%) and 1,811 to 1,589 o200k tokens (-12.3%). Including `instructions`, the model-facing payload drops from 8,080 to 6,623 bytes (-18.0%) and 1,961 to 1,651 o200k tokens (-15.8%). In a real Pi + Android emulator run, C lowers actual first-turn API input by 220 tokens per request (median; range -236 to -204) and lowers matched-turn total tokens by 633 (median; 10 pairs). All 15 C runs reached the task outcome; one drag run timed out after the drop landed. No schema or copy style errors were found.

D_empty_instructions removes the remaining 250 characters and 62 o200k tokens from the wire, but Pi in this experiment never puts `initialize.instructions` into the model prompt, so its model effect cannot be decided here. That choice is left below.

## 2. Baseline measurement

Measured from the real `initialize` and `tools/list` responses, compact JSON:

| Item | Bytes | o200k | cl100k |
|---|---:|---:|---:|
| `instructions` (A_current) | 661 | 150 | 149 |
| `tools/list` array (4 tools) | 7,419 | 1,811 | 1,760 |
| `tools/list` response line | 7,463 | 1,827 | 1,775 |
| `initialize` response line | 849 | - | - |
| `description` strings (46 fields) | 3,375 | 900 | - |

Per tool in A_current:

| Tool | Bytes | o200k | Description bytes | Description o200k |
|---|---:|---:|---:|---:|
| `snapshot` | 629 | 138 | 274 | 60 |
| `screen` | 933 | 213 | 511 | 120 |
| `act` | 5,458 | 1,369 | 2,458 | 690 |
| `devices` | 394 | 92 | 132 | 30 |
| **Total** | **7,419** | **1,811** | **3,375** | **900** |

`act` is 73.6% of the tools array by bytes. All 46 descriptions are present; `device` is repeated 3 times (one each on `snapshot`, `screen`, `act`), because `devices` has no parameters. There is no fourth `device` parameter.

## 3. Variants

All variants use the same 4 tools, `$defs`, action order, types, constraints, titles, annotations and `serverInfo`. Only `instructions` and `description` strings differ. The structural check removes every description and compares the full JSON tree; it passes.

- **A_current**: live instructions and live descriptions.
- **B_short_instructions**: 250-character instructions; live descriptions.
- **C_concise_copy**: 250-character instructions; all 46 descriptions shortened to short active sentences.
- **D_empty_instructions**: no `instructions` field; the same concise descriptions as C.

C instructions:

> Call one tool at a time. Use fresh `@eN` refs from the latest `snapshot` or action result. Call `devices` for device ids. Pass `device` when several devices are connected. Call `screen` with `annotate`, then with `resolve`. No tool requires approval.

C tool descriptions:

- `snapshot`: Read the screen as text with `@eN` refs. Set `json` to true for Observation JSON.
- `screen`: Capture the screen as PNG. Set `annotate` to add `#N` boxes. Set `resolve` to replace `#N` labels with coordinates from the last annotated capture. Do not set both.
- `act`: Run one action and return what changed. `action.kind` is `tap`, `type`, `press`, `swipe`, `drag`, `scroll`, `set` or `pinch`. Get `@eN` refs from `snapshot`. `tap` accepts `count` and `long`.
- `devices`: List connected devices with id, model, OS, tier and lease. Pass an id in `device` when several are connected.

All 46 C descriptions are in `raw/variants/C_concise_copy.json`; the full field-by-field comparison is in `raw/copy_ledger.json`, `raw/copy_ledger_table.md` and Appendix A.

### 3.1 Payload sizes

| Variant | Instructions bytes / o200k | Tools bytes / o200k | Instructions + tools bytes / o200k | Init response line | Tools response line |
|---|---:|---:|---:|---:|---:|
| A_current | 661 / 150 | 7,419 / 1,811 | 8,080 / 1,961 | 849 | 7,463 |
| B_short_instructions | 250 / 62 | 7,419 / 1,811 | 7,669 / 1,873 | 438 | 7,463 |
| C_concise_copy | 250 / 62 | 6,373 / 1,589 | 6,623 / 1,651 | 438 | 6,417 |
| D_empty_instructions | 0 / 0 | 6,373 / 1,589 | 6,373 / 1,589 | 170 | 6,417 |

C versus A: -1,457 bytes and -310 o200k tokens (-18.0% bytes, -15.8% o200k). D versus C: another -250 bytes and -62 o200k tokens on the wire. The `tools/list` response-line and initialize-line byte counts are in `raw/variant_handshakes.json`; those captures came from the real binary through the proxy.

### 3.2 Description savings by group

| Group | Fields | Old bytes | New bytes | Δ bytes | Old o200k | New o200k | Δ o200k |
|---|---:|---:|---:|---:|---:|---:|---:|
| Tool descriptions | 4 | 663 | 545 | -118 | 179 | 154 | -25 |
| `device` descriptions | 3 | 303 | 186 | -117 | 63 | 45 | -18 |
| Action `kind` descriptions | 8 | 326 | 199 | -127 | 94 | 48 | -46 |
| `secret` descriptions | 2 | 180 | 94 | -86 | 40 | 22 | -18 |
| Direction descriptions | 2 | 104 | 103 | -1 | 34 | 33 | -1 |
| Other fields | 27 | 1,799 | 1,202 | -597 | 490 | 374 | -116 |
| **Total** | **46** | **3,375** | **2,329** | **-1,046** | **900** | **676** | **-224** |

Per-tool description deltas: `snapshot` -101 B / -16 o200k, `screen` -183 B / -36, `act` -739 B / -168, `devices` -23 B / -4. The largest single reductions are `screen` tool description (-56 B / -13), `delay_ms` (-47 B / -10), `resolve` (-45 B / -8), `snapshot.json` (-44 B / -7), and `annotate` (-43 B / -9). The shortest improvement comes from the two direction descriptions (-1 B total); shortening them further would need a different meaning, not word trimming.

Style check on all 46 new descriptions and the 250-character instructions: no semicolon, no slash, no sentence over 25 words, no empty description. Result: `style_issues: []` in `raw/copy_ledger.json`.

## 4. Real model and device experiment

Method: Pi `1.12.0` with an isolated agent directory, `--no-session --no-skills --no-prompt-templates --no-context-files --no-builtin-tools`, provider `opencode-go`, model `deepseek-v4.1-flash`; MCP server via `raw/scripts/proxy_server.py` over the real `target/debug/phonedriver mcp`; Android testbed `dev.phonedriver.testbed` on `emulator-5562` (API 36, 2560x1600 landscape). The proxy replaced only the `initialize.instructions` and `tools/list` tool copy. Every tool call still went to the real binary and daemon. Device outcome came from the testbed `PUTB` logcat, not from the model reply.

Tasks (10): `taps-toggle`, `text-plain`, `list-devices`, `screen-coords`, `set-form` (2 rounds each); `scroll-row40`, `drag-card`, `key-combo`, `swipe-gesture`, `pinch-gestures` (1 round each). Every variant exercised all 4 tools and all 8 actions in at least one task. Runs were shuffled with a fixed seed; raw run order is in `raw/runs/`. Total: 60 runs, 15 per variant.

Command:

```text
python3 docs/spikes/mcp-copy/scripts/run_copy_e2e.py --variants A_current,B_short_instructions,C_concise_copy,D_empty_instructions --tasks taps-toggle,text-plain,list-devices,screen-coords,set-form,scroll-row40,drag-card,key-combo,swipe-gesture,pinch-gestures --rounds 1
python3 docs/spikes/mcp-copy/scripts/run_copy_e2e.py --variants A_current,B_short_instructions,C_concise_copy,D_empty_instructions --tasks taps-toggle,text-plain,list-devices,screen-coords,set-form --rounds 2 --seed 20261228
```

### 4.1 Outcomes and selection

| Variant | Runs | Outcome success | Completed without timeout | Planned selection | Timeouts | Tool/param errors | Median turns | Median total tokens | Median first-turn input | Median wall s |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A_current | 15 | 14/15 | 14/15 | 15/15 | 1 | 2/2 | 3 | 8,430 | 2,398 | 8.29 |
| B_short_instructions | 15 | 15/15 | 15/15 | 15/15 | 0 | 0/0 | 3 | 8,425 | 2,402 | 8.05 |
| C_concise_copy | 15 | 15/15 | 14/15 | 15/15 | 1 | 0/0 | 3 | 7,770 | 2,180 | 8.66 |
| D_empty_instructions | 15 | 15/15 | 15/15 | 15/15 | 0 | 0/0 | 3 | 7,774 | 2,178 | 8.12 |

Per-task outcome (successes/runs):

| Task | A | B | C | D |
|---|---|---|---|---|
| `taps-toggle` | 2/2 | 2/2 | 2/2 | 2/2 |
| `text-plain` | 2/2 | 2/2 | 2/2 | 2/2 |
| `list-devices` | 2/2 | 2/2 | 2/2 | 2/2 |
| `screen-coords` | 2/2 | 2/2 | 2/2 | 2/2 |
| `set-form` | 2/2 | 2/2 | 2/2 | 2/2 |
| `scroll-row40` | 1/1 | 1/1 | 1/1 | 1/1 |
| `key-combo` | 1/1 | 1/1 | 1/1 | 1/1 |
| `swipe-gesture` | 1/1 | 1/1 | 1/1 | 1/1 |
| `pinch-gestures` | 1/1 | 1/1 | 1/1 | 1/1 |
| `drag-card` | 0/1 | 1/1 | 1/1 | 1/1 |

The single A outcome failure is `drag-card` round 1: the run timed out after 75 s, and its final device drop was `card 0 at 0`, not `card 0 at 1`; it never achieved the requested reorder. C's drag run also timed out at 75 s, but its log contains `reorder_drop card 0 at 1` before timeout, so the outcome is successful and the timeout is counted separately. This task has a known exploration tail from the previous action-space spike (the Reorder screen has no visible confirmation); with one round this difference is not evidence that copy caused or prevented drag success.

A's two parameter errors: one malformed `act` call (`set {field,value}` instead of `fields`), one `snapshot {device:""}` refusal. Both were corrected in-run; all variants otherwise had zero tool errors and zero protocol errors. The two outliers (`A_current__scroll-row40__r1` 47,086 tokens / 10 turns, `A_current__drag-card__r1` 67,987 tokens / 13 turns) dominate the mean; use medians and paired same-turn comparison.

### 4.2 Actual token savings

Pi 1.12.0 in this direct MCP configuration does **not** put `initialize.instructions` into the model prompt. `raw/injection_audit.json` scans the first system message per variant: system sections are only `preamble`, `model`, `cwd`; all 4 MCP tools are in `toolsAdded`; `instructions_in_model_prompt` is false for A/B/C/D. `toolsAdded` payload is 6,850 bytes in A/B versus 5,804 bytes in C/D, matching the -1,046-byte tools list difference. Therefore A vs B and C vs D isolate wire behavior in this client, not model behavior.

Paired runs with the same task/round, timeouts excluded:

| Comparison | First-turn input token delta median (range) | Same-turn total token delta median (n, range) | All matched total median |
|---|---:|---:|---:|
| A -> B (instructions only) | +3 (-13..+19) | +1 (8, -206..+48) | -6.5 |
| B -> C (descriptions) | -223 (-239..-207) | -615 (12, -1085..-385) | -631 |
| C -> D (drop instructions) | -1 (-17..+15) | +9 (11, -374..+328) | +22.5 |
| A -> C (recommended) | -220 (-236..-204) | -633 (10, -1115..-378) | -709.5 |
| A -> D | -221 (-237..-205) | -640 (8, -1010..-394) | -666.5 |

The first-turn actual API saving is about 220 tokens per request for C, consistent with 222 o200k tokens saved from `tools/list`; the small run-to-run spread (-204 to -239) is provider tokenization noise. On runs with the same number of turns, total tokens fall by about 615-640, showing the schema copy is re-paid across turns. A vs B and C vs D show no meaningful model-token effect in this Pi mode because Pi does not inject the server instructions. For clients that do inject `instructions`, the wire cost falls by 88 o200k tokens (B/C vs A) or 62 more (D vs C); that behavior was not observed in Pi direct mode.

## 5. What this means and what is left to choose

Recommend C_concise_copy if the server is expected to serve general MCP clients. It keeps a short cross-tool instruction set and cuts the dominant per-request cost (descriptions) with no observed outcome or selection loss. The copy-only savings are real but bounded: most of the remaining `act` size is structural JSON (four `kind` fields, 8 action variants, required constraints, nested field schema), not prose. Removing schema constraints or changing the tool/action shape was out of scope and remains a product/API decision.

Choices left to you because this experiment cannot settle them:

1. **Keep short instructions (C) or remove them (D).** D saves another 250 bytes / 62 o200k tokens on the wire. Pi direct mode ignores instructions entirely, so it cannot tell you whether D hurts other clients; the MCP spec leaves use of server instructions to the client. Pick based on the clients you intend to support.
2. **Target client and model set.** Only Pi 1.12.0 direct MCP with `opencode-go/deepseek-v4.1-flash` was tested. Other hosts, especially Codex or Claude Code, may inject `initialize.instructions` and may tokenize or show tool schema differently.
3. **Whether to pursue schema/host changes for bigger savings.** The next large block is `act` structure, not copy. Progressive tool discovery or a different action schema changes the contract and needs a separate experiment and product decision.
4. **Whether to apply C to production and commit.** C is now applied in `crates/cli/src/mcp.rs` with the exact copy from `raw/variants/C_concise_copy.json`; nothing is committed or pushed.

## 6. Reproduction

Files:

- `docs/spikes/mcp-copy/scripts/measure_copy.py` and `raw/baseline/`: baseline capture and per-field sizes.
- `docs/spikes/mcp-copy/scripts/make_variants.py`, `capture_variants.py`, `field_ledger.py`: variant generation, real handshake capture and structural/style ledger.
- `docs/spikes/mcp-copy/scripts/proxy_server.py`: transparent MCP proxy replacing only instructions and `tools/list` copy.
- `docs/spikes/mcp-copy/scripts/run_copy_e2e.py`: randomized real Pi + Android testbed run, device log checks and raw saving.
- `docs/spikes/mcp-copy/scripts/analyze_copy.py`: recomputed outcomes, selection, token pairs and `raw/analysis.json` / `raw/outcomes.json`.
- `docs/spikes/mcp-copy/raw/runs/<run-id>/`: `pi.jsonl`, `proxy.jsonl`, `logcat.txt`, `meta.json` for all 60 runs.
- `docs/spikes/mcp-copy/raw/injection_audit.json`, `variant_handshakes.json`, `copy_ledger.json`, `analysis.json`.

Computed checks:

```text
python3 docs/spikes/mcp-copy/scripts/analyze_copy.py
python3 docs/spikes/mcp-copy/scripts/field_ledger.py
python3 docs/spikes/mcp-copy/scripts/audit_injection.py
```

## Appendix A: field-by-field description ledger

Old B / new B and o200k token counts for every description, generated from `raw/copy_ledger.json`.

| Field | Old B | New B | Δ B | Old o200k | New o200k | Δ o200k |
|---|---:|---:|---:|---:|---:|---:|
| `act (tool)` | 212 | 191 | -21 | 67 | 62 | -5 |
| `act.action argument` | 66 | 38 | -28 | 16 | 11 | -5 |
| `act.action definition` | 66 | 38 | -28 | 16 | 11 | -5 |
| `act.device` | 101 | 62 | -39 | 21 | 15 | -6 |
| `act.drag.from` | 67 | 52 | -15 | 25 | 22 | -3 |
| `act.drag.kind` | 44 | 27 | -17 | 12 | 6 | -6 |
| `act.drag.ms` | 69 | 51 | -18 | 13 | 11 | -2 |
| `act.drag.to` | 65 | 50 | -15 | 25 | 22 | -3 |
| `act.pinch.direction` | 43 | 42 | -1 | 16 | 15 | -1 |
| `act.pinch.kind` | 41 | 23 | -18 | 12 | 6 | -6 |
| `act.press.chord` | 81 | 59 | -22 | 24 | 15 | -9 |
| `act.press.delay_ms` | 108 | 61 | -47 | 25 | 15 | -10 |
| `act.press.hold_ms` | 75 | 59 | -16 | 19 | 18 | -1 |
| `act.press.key` | 93 | 54 | -39 | 25 | 14 | -11 |
| `act.press.key.oneOf[0]` | 21 | 17 | -4 | 6 | 5 | -1 |
| `act.press.key.oneOf[1]` | 23 | 23 | 0 | 6 | 6 | 0 |
| `act.press.key.oneOf[1].items` | 21 | 17 | -4 | 6 | 5 | -1 |
| `act.press.kind` | 29 | 23 | -6 | 9 | 6 | -3 |
| `act.scroll.direction` | 61 | 61 | 0 | 18 | 18 | 0 |
| `act.scroll.kind` | 33 | 14 | -19 | 10 | 4 | -6 |
| `act.scroll.until` | 100 | 57 | -43 | 32 | 24 | -8 |
| `act.set.fields` | 69 | 50 | -19 | 15 | 11 | -4 |
| `act.set.fields[].field` | 55 | 40 | -15 | 20 | 17 | -3 |
| `act.set.fields[].secret` | 90 | 47 | -43 | 20 | 11 | -9 |
| `act.set.fields[].value` | 60 | 60 | 0 | 18 | 18 | 0 |
| `act.set.kind` | 52 | 36 | -16 | 14 | 8 | -6 |
| `act.swipe.from` | 33 | 21 | -12 | 9 | 7 | -2 |
| `act.swipe.kind` | 43 | 25 | -18 | 12 | 5 | -7 |
| `act.swipe.ms` | 45 | 28 | -17 | 10 | 8 | -2 |
| `act.swipe.to` | 31 | 19 | -12 | 9 | 7 | -2 |
| `act.tap.count` | 73 | 52 | -21 | 26 | 21 | -5 |
| `act.tap.kind` | 40 | 24 | -16 | 12 | 6 | -6 |
| `act.tap.long` | 70 | 50 | -20 | 20 | 18 | -2 |
| `act.tap.target` | 100 | 69 | -31 | 32 | 27 | -5 |
| `act.type.into` | 81 | 53 | -28 | 19 | 13 | -6 |
| `act.type.kind` | 44 | 27 | -17 | 13 | 7 | -6 |
| `act.type.secret` | 90 | 47 | -43 | 20 | 11 | -9 |
| `act.type.text` | 63 | 52 | -11 | 18 | 16 | -2 |
| `devices (tool)` | 132 | 109 | -23 | 30 | 26 | -4 |
| `screen (tool)` | 220 | 164 | -56 | 56 | 43 | -13 |
| `screen.annotate` | 79 | 36 | -43 | 20 | 11 | -9 |
| `screen.device` | 101 | 62 | -39 | 21 | 15 | -6 |
| `screen.resolve` | 111 | 66 | -45 | 23 | 15 | -8 |
| `snapshot (tool)` | 99 | 81 | -18 | 26 | 23 | -3 |
| `snapshot.device` | 101 | 62 | -39 | 21 | 15 | -6 |
| `snapshot.json` | 74 | 30 | -44 | 13 | 6 | -7 |
