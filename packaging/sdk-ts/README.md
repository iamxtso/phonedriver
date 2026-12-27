# phonedriver-sdk (TypeScript)

Write a mobile test in TypeScript. It drives a real device or an emulator through [phonedriver](https://github.com/iamxtso/phonedriver) with no model in the loop: each call goes straight to the phonedriver daemon, each result is typed, each refusal is an error class with its hint and the screen it happened on.

```ts
import { connect } from "phonedriver-sdk";

const phone = await connect({ device: "android:emulator-5554" });
await phone.launch("com.example.app", { restart: true });
await phone.tap("Sign in");
await phone.type("ada@example.com", { into: "Email" });
await phone.type(process.env.PASSWORD!, { into: "Password", secret: true });
await phone.tap("Continue");
await phone.check("Welcome", { equals: "Ada" });
await phone.close();
```

It needs the `phonedriver` binary (`phonedriver` on the path, or the one `npx -y phonedriver --version` downloads and caches; or pass `bin`, or set `PHONEDRIVER_BIN`) and Node 18 or later. It has no runtime dependencies. The npm package `phonedriver` is the binary's launcher; this library is `phonedriver-sdk`.

It ships ES modules (`dist/esm`) and CommonJS (`dist/cjs`), each with its own types, so `import` works in ESM and TypeScript projects and `require("phonedriver-sdk")` works in Jest as React Native and Detox projects set it up. The two builds have classes of their own: an error thrown by the CommonJS build is not `instanceof` the ESM build's `PhonedriverError`, so in a project that loads both, compare `e.kind` (or `e.name`) instead.

## How it works

`connect()` opens the daemon's socket (a named pipe on Windows) and speaks its JSON-RPC protocol directly. When no daemon listens, the `phonedriver` binary starts one. The SDK needs phonedriver 0.2.0 or newer: with an older one `connect()` raises `VersionMismatch`. Each phone is a session of its own: it holds the device's lease until `close()` runs or your test process dies. Calls on one phone run one at a time.

A call with no answer in `callTimeoutMs` (300 s) throws `ServerError` and closes the connection, which tells the daemon to end the call. The next call opens a new session (`phone.session` changes) and, if the daemon still holds the device for the old one, waits for it within its own timeout. When the daemon goes away or is restarted, the next call reconnects the same way, and sets again the standing orders that `expect` with `keep` set. A call that was already sent is never sent again.

A daemon of another version is shut down and replaced only when it reports no other client and no device is leased by a session still at work. Otherwise `connect()` throws `VersionMismatch` and leaves it running: run `phonedriver daemon stop` when the others are done.

## The calls

`phone.call("snapshot", { elements: true })` returns the canonical `Observation` JSON in `.data` (`windows` and flat `elements`); add `full: true` for every raw tree node, including hidden and non-rendered ones. `find(text)` returns the rendered matching elements.



| Call | What it does |
|---|---|
| `launch(app, {restart, grant, path, vars})` | open an app by name or id; returns its first screen |
| `open(url, {app})` | open a link or deep link |
| `find(text)` | the `Element[]` a text target names: `ref`, `role`, `label`, `value`, `hint`, `id`, `bounds`, `state`, `actions`, `source` |
| `tap(target, {role, count, long, select, then})` | `@e3`, `#id`, a text on screen, or `x,y` |
| `type(text, {into, mode, submit, append, secret, then})` | with `secret: true` the text is masked in every reply |
| `set(fields)` | `{Name: "Ada", "Dark theme": "on"}` or `[{field, value, secret?}]`; each field is read back |
| `scroll(direction, {in, until, max, collect})` | `until` scrolls to a text |
| `swipe(direction?, {from, to, pinch, distance, fast})` | a finger gesture |
| `press(key)`, `back()` | `home`, `back`, `enter`, `hide-keyboard`, and so on |
| `wait(condition?, {log, notification, vpn, app, timeoutMs})` | a text shows, `gone:<text>`, `settled`, a log line |
| `check(target, {equals, as})` | a `Reading` (`label`, `value`); with `equals`, a different value throws `NotAsExpected` |
| `replay(file, {save, from, vars, anyBuild, screens, as})` | run a saved steps file; a `ReplayReply` with `.steps`, `.ms`, `.verified`, `.assertions[]`, `.latency[]` (the `within_ms` steps), `.arrived`, `.devices`. With `save: true`, write the session's steps to the file |
| `bug({output, last, text, md})` | a bug report of the last calls; `.path`, `.stepsPath`, or with `md` or `text` the report as `.text` |
| `devices({boot})`, `apps({action, app})`, `logs(...)` | `.devices[]`, `.apps[]`, and `.app`, `.output`, `.omitted`, `.crash` |
| `shell(command, {grep, head, settle, secret})` | `.exit`, `.stdout`, `.stderr`, `.timedOut`, `.ms`; a nonzero exit is not an error. The two streams are tidied, see below |
| `batch(steps, {expect, timeoutMs})` | steps such as `{tool: "tap", target: "Save"}`; a `{tool: "check", target: "Total", as: "before"}` before a change and a `{tool: "check_same", target: "Total", from: "before"}` after it hold the value to that reading in the one call, and an older daemon says so before anything is sent; the step that fails throws its own error with `data.step` |
| `record(action, {path, fps, ripples})` | `"start"` or `"stop"`; a `Recording` with `.path` and, once stopped, `.ms`, `.bytes`, `.frames`, `.width`, `.height`, `.steps`, `.stepsPath` |
| `fork({n, stop})`, `forkList()`, `forkRm(...)` | copies of an emulator or Simulator: `.of`, `.forks[]` |
| `clear`, `checkpoint`, `rewind`, `release` | a field emptied, saved app states, the device let go |
| `clipboard`, `files`, `setting`, `network`, `location`, `camera`, `env`, `demo` | device controls: clipboard, allowed-folder files, system settings, network shaping, location, emulator camera, pinned environment and status-bar dressing |
| `where`, `perf`, `storage`, `drain`, `routes`, `expect` | what the daemon measured or holds; `reply.data` is its object |
| `screen({command, annotate, output, edgeThreshWeak, edgeThreshStrong, minArea, minRect, minRound, minNestedArea, distance, features, threshold, debug, screenshot, string})` | capture the screen PNG (optionally annotated) or resolve `#N` labels from an annotated screenshot |
| `call(name, args)` | a verb by name with the server's argument names, or any method of the daemon |
| `evidence(id, {waitMs})` | the recorded receipt of one action: `.action` (what it did) and `.pictures[]` (the state of its before/after captures: `ready`, `pending`, `unchanged`, `withheld` or `unavailable`). `waitMs` (0 to 30000, default 0) waits for captures still being written. A lookup is local: no lease, and it works from another session |
| `evidenceImage(id, index, side)` | the PNG `Buffer` of one capture of that evidence; `side` is `"before"` or `"after"`. Only a `ready` reference answers |
| `assertText(text, {timeoutMs})`, `assertNoText(text)`, `assertValue(target, expected, {timeoutMs})`, `assertScreen(landmark, {timeoutMs})` | hold the screen to a condition; one that does not hold throws `AssertFailed` |
| `assertAudit()`, `assertNetClean()`, `assertNetSeen(request, {timeoutMs})` | no unnamed or faulty controls; no failed request; a request seen |
| `assertPerf({jank, slowUi, worstMs, memMb, cpu, threads})`, `assertStorage({clean, maxAdded, noSecrets})` | frame, memory and storage budgets |
| `close()` | release the device and end the session |

`shell` does not hand back raw bytes. ANSI codes, carriage returns and trailing blank lines are removed, a line is cut at 300 characters, and `head` (40 by default) caps the lines of `stdout` and `stderr` together, standard output first, one of them spent on the `stderr:` mark between them. `omitted` counts the lines `head` left out; `head: 0` keeps every line.

Calls that act also take `timeoutMs` and `noSettle`. Every `Reply` has `.text`, a short rendering for people and logs, and `.data`, the daemon's object. `AssertFailed` carries `data.kind`, `data.expected`, `data.actual` and `data.waited_ms`.

Pass `evidence: true` on a raw `act` call or start the MCP server with `phonedriver mcp --evidence`. A recorded action returns `data.evidence_id` (MCP: `structuredContent.evidence_id`). A failed call throws a `PhonedriverError`; its `data` can also carry the ID. Typed verbs such as `tap` do not request an ID. A missing ID does not mean the input failed.

```ts
const receipt = await phone.evidence(id, { waitMs: 3000 });
const pair = receipt.pictures[0];
if (pair?.state === "ready") {
  const before = await phone.evidenceImage(id, 0, "before");
  const after = await phone.evidenceImage(id, 0, "after");
}
```

If a picture is still `pending`, query the same ID again. Do not repeat the input. A ready pair does not imply that the action succeeded. Check `receipt.action.ok` separately.

`replay`, `bug`, `launch` with `path` or `vars`, and `screen` with `command: "resolve"` run the binary in the same session; a failure is typed by its exit code. Unless the phone was given `callTimeoutMs`, `replay` and `bug` may take an hour; each takes a `callTimeoutMs` of its own too. A command past its time, or one in flight when `close()` runs, is stopped with every process it started. `replay` with `as` names its devices itself, so the phone's device is not passed.

## Refusals are typed

A call that phonedriver refuses throws a `PhonedriverError` (or the subclass for its kind: `NotFound`, `Ambiguous`, `StaleRef`, `OffScreen`, `Timeout`, `NotAsExpected`, and the rest of the table in [docs/protocol.md](../../docs/protocol.md)). It carries `code`, `kind`, `reason`, `hint`, `screen` (the screen at the failure, when the server sent one) and `data`. `error.message` is the reason, the `hint:` line and the screen.

```ts
try {
  await phone.tap("Sgn in");
} catch (e) {
  if (e instanceof NotFound) console.log(e.hint, e.screen);
}
```

## Secrets

`type(text, {secret: true})` and `set` fields with `secret: true` send the text in the request to the daemon (never on a command line); the daemon masks it in every reply, error and trace. The SDK keeps no copy and writes no log.

## In a test runner

```ts
import { after, before, test } from "node:test"; // or Vitest's beforeAll/afterAll
import { connect, type Phone } from "phonedriver-sdk";

let phone: Phone;
before(async () => { phone = await connect(); });   // device from PHONEDRIVER_DEVICE
after(() => phone.close());                         // releases the device even when a test failed
```

`withPhone(async (phone) => {...})`, with options first if you need them, does the same for one block. [examples/login.test.ts](examples/login.test.ts) is the whole file.

## Kept in step with phonedriver

The calls above are generated from [`packaging/sdk/verbs.json`](../sdk/verbs.json) by `node packaging/sdk/generate.mjs` (`--check` fails when the committed code is stale), and a server test (`mcp::the_sdks_verbs_are_tools_the_server_has_and_arguments_it_takes`) fails when a tool or an argument in that file is renamed or removed, or when the server gains one the file does not list. The Python SDK is generated from the same file.

## Develop

```sh
npm install
npm run typecheck    # tsc, strict
npm test             # unit tests against a fake daemon
```

Not published: no version is on npm.
