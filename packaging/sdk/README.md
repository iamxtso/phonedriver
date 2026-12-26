# The SDKs' shared description

`verbs.json` lists each SDK verb and its arguments; `errors.json` lists the error kinds of [docs/protocol.md](../../docs/protocol.md#errors). `generate.mjs` writes the verb and error layers of [`sdk-ts`](../sdk-ts) and [`sdk-py`](../sdk-py) from them. The SDKs speak to the daemon over its socket (decision D1042).

```sh
node packaging/sdk/generate.mjs           # write sdk-ts/src/generated.ts and sdk-py/phonedriver/_generated.py
node packaging/sdk/generate.mjs --check   # fail when a committed file is not what these two files generate
```

A verb has a `name`; the wrapped MCP tools (`screen`, `devices`) carry `"tool"`, ordinary daemon verbs carry `"method"`, and verbs the SDKs run the binary for carry `"cli": true`; `positional` arguments, `options`, and a `reply` kind (`screen`, `text`, `elements`, `reading`, `screenshot`, `snapshot`, `devices`, `apps`, `logs`, `shell`, `batch`, `forked`, `forks`, `record`, `replay`, `bug`). `fixed` arguments and `step` say how the tool is called. An argument has a wire `name` and a `type`: `string`, `int`, `number`, `bool`, `string[]`, `map`, `fields`, `steps`, or `enum:a|b`. An option marked `sdk_only` is not in the tool's schema.

`unwrapped_tools` names the server's tools no verb covers. `not_in_sdk` names arguments a wrapped tool takes that the SDKs leave out on purpose: the MCP `screen` argument `resolve` corresponds to the CLI/SDK `string` option, so it is listed under `not_in_sdk.screen`. The MCP server exposes `snapshot`, `screen`, `act` and `devices`; `screen` and `devices` are wrapped by verbs here, while `snapshot` and `act` are listed under `unwrapped_tools`.

`wire.json` lists, for each verb and a sample of its arguments, the methods and parameters it sends the daemon (the session is left out). `cli.json` lists the command line each CLI-backed verb runs, and both SDKs' tests hold to it. `test/socket-vectors.json` holds environments and the socket or pipe path `crates/cli/src/daemon/socket.rs` computes for each; both SDKs' tests check every case on every OS. `fake-phonedriver.mjs` is the fake daemon both SDKs' tests run against, so the Python tests need `node`.

## Keeping the SDKs in step

- `daemon::the_daemon_takes_every_request_the_sdks_send` (`crates/cli/tests/daemon.rs`) sends every request of `wire.json` to the daemon on a fake phone and fails on an unknown method or parameter. Both SDKs' tests fail when a verb sends anything else than `wire.json` says.
- `node packaging/sdk/generate.mjs --check --bin target/debug/phonedriver` fails when a generated file is stale, and when `verbs.json` differs from what `phonedriver mcp` serves in `tools/list`: `packaging/sdk/check-tools.mjs` compares wrapped tool names, argument types and enums, and required arguments.

## Live checks

`live/live.mjs` runs the SDKs' login example against a device, N times, and checks each run against the testbed app's own log (Android: `logcat -s PUTB:I`; Simulator: `Documents/putb.log`) and that the typed secret appears nowhere in the test's output or the log. `live/refusals.py` provokes each refusal kind it can on the Android testbed and prints the class, code and hint that came back.
