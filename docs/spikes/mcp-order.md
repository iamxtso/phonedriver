# MCP action and tool order experiment

Date: 2026-12-27. Scope: live `phonedriver mcp` (0.2.1) with the C copy already applied. This spike changed no production file. Raw data and scripts are under `docs/spikes/mcp-order/`.

## 1. Question and recommendation

Question: do the ordering of `act` action kinds in `act.description`, `$defs.action.oneOf` and `tools/list` change which tool or action a model chooses, task success, tokens or latency?

Result: no outcome, token or latency difference was observed in 108 real runs. All 108 AI runs reached the device outcome with no timeout; one parameter error was corrected in-run. The only order-sensitive observation was on `fill-name`: with both the description and the schema in alphabetical action order (`set` before `type`), the model chose `set` in 7 of 8 runs (`type` in 1), against 8 of 8 `type` for the semantic order. Changing only the description order or only the schema order did not reproduce that shift (2 of 8 and 3 of 8 `set`). That is an exploratory signal on one ambiguous task, not a task-success improvement: both actions achieved the same verified field value and token/latency medians did not move.

Recommendation: keep the current order:

- `act` description and `$defs.action.oneOf`: `tap, type, press, swipe, drag, scroll, set, pinch`.
- `tools/list`: `snapshot, screen, act, devices`.

Do not reorder the API for the observed fill-name shift. If the product wants `type` preferred for text entry, change the field description or task wording, not the order based on this evidence.

## 2. Orders tested

Action orders:

| Name | Order |
|---|---|
| current | tap, type, press, swipe, drag, scroll, set, pinch |
| frequency | tap, type, scroll, drag, swipe, set, press, pinch |
| semantic | tap, type, press, scroll, swipe, set, drag, pinch |
| alphabetical | drag, pinch, press, scroll, set, swipe, tap, type |

Frequency came from observed action calls in the previous real transcripts: tap 67, type 27, scroll 19, drag 14, swipe 12, set 11, press 10, pinch 5. Semantic is the earlier workflow order from the MCP action-space spike. Alphabetical is the control.

The mode `both` changes the `act.description` action list and reorders `$defs.action.oneOf` together. `desc` changes only the description list; `schema` changes only the `oneOf` array. Schema structure after sorting the action variants is identical in every variant.

Tool orders tested in `tools/list`:

| Name | Order |
|---|---|
| current | snapshot, screen, act, devices |
| frequency | snapshot, act, screen, devices |
| reverse | devices, act, screen, snapshot |

All action-order and tool-order variants serialize to the same 6,373 bytes / 1,589 o200k tokens; order changes cannot change context cost.

## 3. Method

Environment: Pi 1.12.0, direct MCP, provider `opencode-go`, model `deepseek-v4.1-flash`; proxy over the real `target/debug/phonedriver mcp`; Android testbed on `emulator-5562` (API 36). Outcome is read from testbed `PUTB` logcat, not from the model reply.

Tasks for the action-order experiment:

| Task | Tab | Prompt summary | Valid mechanisms |
|---|---|---|---|
| `toggle-dark` | Taps | Turn the Dark theme switch on | tap or set |
| `form-dark` | Form | Turn the Dark theme switch on | tap or set |
| `fill-name` | Form | Put `Ada` in the Name field | type or set |
| `scroll-row40` | List | Scroll to Row 40 and tap it | scroll, swipe or drag |

Every variant was run on every task; order was shuffled with a fixed seed. Main experiment: 4 orders x 4 tasks x 3 rounds = 48 runs. Placement follow-up: `desc`/`schema` modes for current and semantic (16 runs), alphabetical `desc` and `schema` on `fill-name` (6 runs), and 5 extra rounds for alphabetical `both`/`desc`/`schema` and semantic `both` on `fill-name` (20 runs). Tool-order experiment: 3 orders x 3 tasks x 2 rounds = 18 runs (`tool-toggle`, `tool-screenshot`, `tool-list-devices`). Total 108 runs.

## 4. Results

### 4.1 Success, tokens, latency

Main 4-order experiment (12 runs each):

| Order | Success | Timeout | Median turns | Median total tokens | Median wall s | Tool errors |
|---|---:|---:|---:|---:|---:|---:|
| current | 12/12 | 0 | 3 | 7,654.5 | 7.04 | 0 |
| frequency | 12/12 | 0 | 3 | 7,658 | 6.73 | 0 |
| semantic | 12/12 | 0 | 3 | 7,614.5 | 7.04 | 0 |
| alphabetical | 12/12 | 0 | 3 | 7,681 | 7.09 | 0 |

All 108 runs across all variants reached the device outcome; no run timed out. One parameter error occurred (`order_alphabetical_schema__fill-name__r1`: `set` with singular `field`/`value` instead of `fields`; retried successfully) and was the only tool error. Tokens and wall time follow turns and exploration; no order reduced them.

### 4.2 Mechanism choices

| Task | current both | frequency both | semantic both | alphabetical both |
|---|---|---|---|---|
| `toggle-dark` | tap 3/3 | tap 2, set 1 (n=3) | tap 3/3 | tap 3/3 |
| `form-dark` | tap 3/3 | tap 3/3 | tap 3/3 | tap 3/3 |
| `scroll-row40` | scroll 3/3 | scroll 3/3 | scroll 3/3 | scroll 3/3 |
| `fill-name` | type 2, set 1 (n=3) | type 2, set 1 (n=3) | type 8/8 (n=8) | set 7, type 1 (n=8) |

Placement on `fill-name` (8 runs per alphabetical condition; 2-3 controls for other orders):

| Order / mode | type | set |
|---|---:|---:|
| alphabetical both (set position 4, type position 7) | 1 | 7 |
| alphabetical description only | 6 | 2 |
| alphabetical schema only | 5 | 3 |
| semantic both (type position 1, set position 5) | 8 | 0 |
| current both | 2 | 1 |
| current description only | 1 | 1 |
| current schema only | 1 | 1 |
| frequency both | 2 | 1 |
| semantic description only | 2 | 0 |
| semantic schema only | 2 | 0 |

Exploratory Fisher tests on `fill-name` (two-sided, not adjusted for multiple comparisons): alphabetical both vs semantic both p = 0.0014; alphabetical both vs alphabetical description-only p = 0.0406; alphabetical both vs alphabetical schema-only p = 0.1189; alphabetical both vs the combined single-channel alphabetical runs (5 of 16 set) p = 0.0272. The signal appears only when both lists put `set` before `type`; since the tested sample is one task and one model, treat it as a follow-up hypothesis rather than a general ordering law.

### 4.3 Tool order

All 18 tool-order runs succeeded and every task chose the same first tool in all three tool orders:

| Task | First tool (all orders) | Success |
|---|---|---:|
| `tool-toggle` | snapshot | 2/2 per order |
| `tool-screenshot` | screen | 2/2 per order |
| `tool-list-devices` | devices | 2/2 per order |

Reordering `tools/list` did not change the first tool, turn count or outcome.

## 5. Interpretation and decision

- User-visible success and token/latency cost were flat across every order. The test was not powered to detect small success differences because all 108 runs succeeded; it did detect a clear mechanism shift on one ambiguous text-entry task.
- The description and schema channels appear to combine on `fill-name`: either change alone did not move the choice much, while both together favored `set`. Because the model reached the same device-verified value either way, this does not justify changing the server order.
- Keep current action order and tool order. Keep the earlier copy decision C; this experiment changes no schema, description, code or docs/contract.

## 6. Limits and open product choices

- One model (`opencode-go/deepseek-v4.1-flash`), one client (Pi direct MCP), one Android emulator. Other models or clients may read list order differently.
- Only four ambiguous action tasks and three tool tasks; action ordering across all 8 actions was not fully Latin-square balanced. The fill-name p-values are exploratory.
- All runs succeeded, so small outcome-rate differences would need a larger task set to detect.
- Open product choice: whether text entry should prefer `type` over `set` in prompts/descriptions, and whether to spend more runs on the alphabetical-both interaction. Neither changes the current recommendation to keep order.

## 7. Reproduction

```text
python3 docs/spikes/mcp-order/scripts/make_order_variants.py
python3 docs/spikes/mcp-order/scripts/run_order_e2e.py --variants order_current_both,order_frequency_both,order_semantic_both,order_alphabetical_both --tasks toggle-dark,form-dark,fill-name,scroll-row40 --rounds 3 --seed 20261229
python3 docs/spikes/mcp-order/scripts/run_order_e2e.py --variants order_current_desc,order_current_schema,order_semantic_desc,order_semantic_schema --tasks toggle-dark,fill-name --rounds 2 --seed 20261230
python3 docs/spikes/mcp-order/scripts/run_order_e2e.py --variants order_alphabetical_desc,order_alphabetical_schema --tasks fill-name --rounds 3 --seed 20261232
python3 docs/spikes/mcp-order/scripts/run_order_e2e.py --variants order_alphabetical_both,order_alphabetical_desc,order_alphabetical_schema,order_semantic_both --tasks fill-name --rounds 8 --seed 20261233
python3 docs/spikes/mcp-order/scripts/run_order_e2e.py --variants tools_current,tools_frequency,tools_reverse --tasks tool-toggle,tool-screenshot,tool-list-devices --rounds 2 --seed 20261231
python3 docs/spikes/mcp-order/scripts/analyze_order.py
```

Raw files: `docs/spikes/mcp-order/raw/runs/<run-id>/` (`pi.jsonl`, `proxy.jsonl`, `logcat.txt`, `meta.json`), `raw/variants/`, `raw/variants_summary.json`, `raw/baseline_handshake.json`, `raw/results.jsonl`, `raw/analysis.json`, `raw/analysis_summary.txt`, and the log files.
