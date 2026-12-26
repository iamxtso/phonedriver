# Shot pair spike: before/after pictures for changed actions

Throwaway spike `spikes/shot-pair` (deleted after the phase); results kept here. Measured on a local API 36 emulator (`emulator-5556`, 1280x800 frames) against the Android testbed and its logcat, on a loaded host (load average about 24), so latency tails are noisy and the ordering matters more than absolute values.

## Source of the before picture (p50/p95 ms, 48 interleaved actions)

| Source | Capture | Send delay | Call |
| --- | --- | --- | --- |
| none (baseline) | 0 / 0 | 2.15 / 3.30 | 765 / 1746 |
| FrameStore latest at begin | 0.004 / 0.023 | 1.27 / 3.69 | 667 / 1291 |
| fresh screenshot request | 19.19 / 257.68 | 21.33 / 258.95 | 622 / 1122 |
| Tracker thumbnail | 0.0005 / 0.001 | 2.19 / 2.69 | no full pixels or timestamp |
| why.rs ring decode | 7.59 / 35.61 | 9.06 / 37.16 | 891 / 2146 |

## Timestamp check

31 frame pairs (29 source + 2 reconnect): all had `before_pts <= send_dev_est_us`, 0 before frames presented after the send. `FrameRef::shown_by` was set on only 6/29 source pairs, so the `now_us` probe is needed; one reconnect pair had a before frame 88 ms ahead of the send-clock estimate, which the fresh-screenshot fallback covers.

## Encoding (1280x800, p50)

| Screen | PNG | JPEG q80 |
| --- | --- | --- |
| Taps | 77 KB, 9.2 ms | 49 KB, 116 ms |
| Settings | 104 KB, 16.0 ms | 61 KB, 170 ms |

PNG is 8x to 12x faster and lossless; a pair is about 209 KB (Settings) or 155 KB (Taps). JPEG q80 saves 37 to 41% of bytes.

## Dedupe, delivery, failures

- Dedupe: exact SHA-256 collapsed 4/11 transitions; tolerant pixel compare (max channel diff <= 8, <= 32 changed pixels) collapsed 9/11.
- Delivery: write always cost 24 ms p50 and 16 writes / 812 KB over 8 taps; buffering and flushing on failure cost 0.001 ms p50 and 0 writes on success, 209 ms for 16 files / 846 KB on failure.
- Failures: every `changed:false` reason (all 10) stored nothing and recorded the reason; timeout stored both halves with `timeout`; stream ended stored before only with `after missing: stream_ended`; reconnect took 1117.85 ms.
- Page compatibility: no D193 or trace page exists in this checkout; `why/page.html` and `live/page.html` read no pair fields, so the pairs needed new page markup.

## Choices settled by the measurements

- Before: FrameStore latest frame at `begin_action` with a device-clock freshness check (`shown_by` or the `now_us` probe); when unproven, take a fresh screenshot barrier, and if still unproven record `missing_before` and never store it.
- After: the settled frame the reply reports on; a stale after frame from a content-based early reply is refreshed asynchronously from the next frame that differs from before.
- Encoding: PNG. Dedupe: tolerant compare against the previous stored image. Delivery: persist changed actions as the session runs (whole-session replay), with a disk budget.

## Left to policy (not settled by experiment)

Retention window and disk budget, default gate (all / changed / failed), whether `--secret` actions store pictures, and whether a CLI/MCP switch is exposed. Decisions: D1438.
