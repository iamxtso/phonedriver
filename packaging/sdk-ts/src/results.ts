import { writeFile } from "node:fs/promises";
import { ServerError } from "./errors.js";

export interface Bounds {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** One element of a snapshot, as the daemon read it. */
export interface Element {
  /** The session's name for it, such as `@e3`; a verb takes it as a target. */
  ref: string;
  /** The role word of a snapshot element: `button`, `textbox`, `switch`. */
  role: string;
  label: string | null;
  value: string | null;
  hint: string | null;
  /** The identifier the app gave it. */
  id: string | null;
  /** Where it is, in screen points. */
  bounds: Bounds;
  /** Such as `enabled`, `focused`, `checked`. */
  state: string[];
  /** What can be done to it: `tap`, `edit`, `scroll_down`. */
  actions: string[];
  /** `tree`, or `ocr` for text read from the pixels. */
  source: string;
}

/** What a call answered: `text` to read or log, and `data`, the daemon's own object. */
export class Reply {
  constructor(
    readonly text: string,
    readonly data: unknown = null,
  ) {}

  includes(text: string): boolean {
    return this.text.includes(text);
  }

  toString(): string {
    return this.text;
  }
}

/** The screen: its elements and their text rendering. */
export class Snapshot extends Reply {
  constructor(
    text: string,
    data: unknown,
    readonly elements: Element[],
  ) {
    super(text, data);
  }
}

/** What `check` read. An element that is shown and has no value has `value` null. */
export class Reading extends Reply {
  readonly shown = true;

  constructor(
    text: string,
    data: unknown,
    readonly label: string,
    readonly value: string | null,
  ) {
    super(text, data);
  }
}

/** The screen as a PNG. */
export class Screenshot extends Reply {
  constructor(
    text: string,
    data: unknown,
    readonly png: Buffer | null,
    readonly width: number,
    readonly height: number,
  ) {
    super(text, data);
  }

  async save(path: string): Promise<void> {
    if (!this.png) throw new Error("this reply holds no image");
    await writeFile(path, this.png);
  }
}

export interface Device {
  id: string;
  model: string;
  os: string;
  tier: string;
  capabilities: unknown;
  /** The session that holds it, if one does. */
  leasedBy: string | null;
  leaseIdleS: number | null;
  connected: boolean;
}

export class Devices extends Reply {
  constructor(
    text: string,
    data: unknown,
    readonly devices: Device[],
  ) {
    super(text, data);
  }
}

export interface App {
  name: string;
  id: string;
}

export class Apps extends Reply {
  constructor(
    text: string,
    data: unknown,
    readonly apps: App[],
  ) {
    super(text, data);
  }
}

export class Logs extends Reply {
  constructor(
    text: string,
    data: unknown,
    readonly app: string | null,
    readonly output: string,
    /** Lines left out. */
    readonly omitted: number,
    /** The last crash of the app, when the log holds one. */
    readonly crash: string | null,
  ) {
    super(text, data);
  }
}

/**
 * A command that ran in the device's shell. A nonzero `exit` is not an error of the call.
 *
 * `stdout` and `stderr` are not the command's raw bytes: ANSI codes, carriage returns and trailing blank lines are
 * removed, a line is cut at 300 characters (with `…`), only lines `grep` matches are kept, and `head` (40 by default)
 * caps the lines of the two together, standard output first, one of them spent on the `stderr:` mark between them.
 * `omitted` counts the lines `head` left out. Pass `head: 0` for every line; the 300 character cap stays.
 */
export class ShellReply extends Reply {
  constructor(
    text: string,
    data: unknown,
    readonly exit: number,
    readonly stdout: string,
    readonly stderr: string,
    readonly timedOut: boolean,
    readonly ms: number,
    readonly omitted: number,
  ) {
    super(text, data);
  }
}

export class BatchReply extends Reply {
  constructor(
    text: string,
    data: unknown,
    /** What each step that ran said. */
    readonly steps: Array<{ summary: string } & Record<string, unknown>>,
  ) {
    super(text, data);
  }
}

export interface ForkedDevice {
  id: string;
  model: string | null;
  os: string | null;
}

const forked = (f: Json): ForkedDevice => ({ id: f?.id ?? null, model: f?.model ?? null, os: f?.os ?? null });

/** What `fork` made. */
export class Forked extends Reply {
  /** The device that was copied. */
  readonly of: string | null;
  readonly ofModel: string | null;
  readonly forks: ForkedDevice[];
  readonly ms: number | null;

  constructor(text: string, data: any) {
    super(text, data);
    this.of = data?.of ?? null;
    this.ofModel = data?.of_model ?? null;
    this.forks = (data?.forks ?? []).map(forked);
    this.ms = data?.ms ?? null;
  }
}

export interface Fork extends ForkedDevice {
  of: string | null;
  /** `booted` or `off`. */
  state: string | null;
  leasedBy: string | null;
}

export class Forks extends Reply {
  readonly forks: Fork[];

  constructor(text: string, data: any) {
    super(text, data);
    this.forks = (data?.forks ?? []).map((f: Json) => ({ ...forked(f), of: f?.of ?? null, state: f?.state ?? null, leasedBy: f?.leased_by ?? null }));
  }
}

/** A recording that began (`path`), or the finished video with its length, size and steps file. */
export class Recording extends Reply {
  readonly path: string | null;
  readonly ms: number | null;
  readonly bytes: number | null;
  readonly frames: number | null;
  readonly width: number | null;
  readonly height: number | null;
  readonly fps: number | null;
  /** How many steps were done meanwhile. */
  readonly steps: number | null;
  readonly stepsPath: string | null;
  /** Why the video ended before `stop`, when it did. */
  readonly early: string | null;

  constructor(text: string, data: any) {
    super(text, data);
    this.path = data?.path ?? null;
    this.ms = data?.ms ?? null;
    this.bytes = data?.bytes ?? null;
    this.frames = data?.frames ?? null;
    this.width = data?.width ?? null;
    this.height = data?.height ?? null;
    this.fps = data?.fps ?? null;
    this.steps = data?.steps ?? null;
    this.stepsPath = data?.steps_path ?? null;
    this.early = data?.early ?? null;
  }
}

/** One captured frame of an action: its hash and its PNG pixel size. */
export interface ImageRef {
  sha256: string;
  width: number;
  height: number;
}

/** What the before/after captures of one action hold: both frames ready, or why they are not. */
export type PictureEvidence =
  | { state: "ready"; before: ImageRef; after: ImageRef }
  | { state: "pending" }
  | { state: "unchanged" }
  | { state: "withheld" }
  | { state: "unavailable"; reason: string };

/** What the daemon recorded about the action an evidence id names. */
export interface ActionEvidence {
  kind: string;
  ok: boolean;
  changed?: boolean;
  settled?: boolean;
  at?: { x: number; y: number };
  path?: Array<{ x: number; y: number }>;
}

/** The action and its captures, which may still be pending when the action has finished. */
export class Evidence extends Reply {
  constructor(
    data: unknown,
    readonly id: string,
    readonly session: string,
    readonly device: string | null,
    readonly action: ActionEvidence,
    readonly pictures: PictureEvidence[],
  ) {
    const states = pictures.map(p => p.state).join(", ");
    super([action.kind, action.ok ? "ok" : "not ok", states].filter(Boolean).join(" · "), data);
  }
}

/** An assertion step of a replay, held or not. */
export interface Assertion {
  step: number;
  ok: boolean;
  summary?: string;
  kind?: string;
  expected?: string;
  actual?: string;
  waited_ms?: number;
  error?: string;
}

/** A step with `within_ms`: how long what it waited for took. */
export interface Latency {
  step: number | null;
  /** The person of a scene, when the step names one. */
  as: string | null;
  ms: number | null;
  withinMs: number | null;
}

/**
 * What `replay --json` reports: how many steps ran and, one by one, the assertions and the timed (`within_ms`)
 * steps. With `save`, `steps` were written to `path` and nothing ran.
 */
export class ReplayReply extends Reply {
  readonly ok: boolean;
  readonly steps: number;
  readonly verified: number;
  readonly ms: number | null;
  readonly asserted: number;
  readonly assertions: Assertion[];
  readonly latency: Latency[];
  /** The text the path's last step waited for. */
  readonly arrived: string | null;
  /** How many devices a scene ran on. */
  readonly devices: number | null;
  readonly path: string | null;

  constructor(text: string, data: any) {
    super(text, data);
    this.ok = data?.ok !== false;
    this.steps = data?.steps ?? 0;
    this.verified = data?.verified ?? 0;
    this.ms = data?.ms ?? null;
    this.asserted = data?.asserted ?? 0;
    this.assertions = data?.assertions ?? [];
    this.latency = (data?.latency ?? []).map((l: Json) => ({ step: l?.step ?? null, as: l?.as ?? null, ms: l?.ms ?? null, withinMs: l?.within_ms ?? null }));
    this.arrived = data?.arrived ?? null;
    this.devices = data?.devices ?? null;
    this.path = data?.path ?? null;
  }
}

/** A bug report: the page written, or with `md` or `text` the report itself as `text`. */
export class BugReport extends Reply {
  readonly path: string | null;
  readonly stepsPath: string | null;
  readonly steps: number | null;
  readonly calls: number | null;
  readonly crashes: number | null;

  constructor(text: string, data: any) {
    super(text, data);
    this.path = data.path ?? null;
    this.stepsPath = data.steps_path ?? null;
    this.steps = data.steps ?? null;
    this.calls = data.calls ?? null;
    this.crashes = data.crashes ?? null;
  }
}

type Json = Record<string, any>;

const ROLE_WORDS: Readonly<Record<string, string>> = {
  text_field: "textbox",
  search_field: "searchbox",
  secure_field: "password",
  menu_item: "menuitem",
  progress_indicator: "progress",
  web_view: "webview",
  other: "group",
};
const TEXT_ENTRY = new Set(["textbox", "searchbox", "password"]);

const flags = (raw: unknown): string[] => (typeof raw === "string" ? raw.split("|").map((f) => f.trim().toLowerCase()).filter(Boolean) : []);

function element(e: Json): Element {
  return {
    ref: `@${e.ref}`,
    role: ROLE_WORDS[e.role] ?? e.role,
    label: e.label ?? null,
    value: e.value ?? null,
    hint: e.hint ?? null,
    id: e.id ?? null,
    bounds: e.bounds,
    state: flags(e.state),
    actions: flags(e.actions),
    source: e.source,
  };
}

/** The elements a text target names, by the daemon's own rules: label, hint, a field's id and value; else a role word. */
export function matching(elements: Element[], query: string): Element[] {
  const alternatives = query.includes("|") ? query.split("|").map((q) => q.trim()).filter(Boolean) : [];
  const queries = [query, ...alternatives].map((q) => q.toLowerCase());
  const names = (e: Element): string[] =>
    [e.label, ...(e.hint?.split(" · ") ?? []), TEXT_ENTRY.has(e.role) ? e.id?.split(":id/").at(-1) : null, e.value].filter((n): n is string => !!n).map((n) => n.toLowerCase());
  const named = queries.map((q) => elements.filter((e) => names(e).some((n) => n.includes(q))));
  return elements.filter((e) => queries.some((q, i) => (named[i]!.length ? named[i]!.includes(e) : e.role === q)));
}

export function snapshotOf(data: Json): Snapshot {
  return new Snapshot(String(data.text ?? ""), data, (data.elements ?? []).map(element));
}

function actionText(data: Json): string {
  let head = `ok ${data.summary}`;
  if (data.verified === true) head += " · verified";
  if (data.verified === false) head += ` · NOT verified${data.unverified?.shows ? `: ${data.unverified.shows}` : ""}`;
  if (data.settled === false && data.settle_ms > 0) head += ` · still animating after ${data.settle_ms}ms`;
  const lines = [head, ...(data.rows ?? []).map((r: string) => `  ${r}`)];
  if (data.observation?.text) lines.push(data.observation.text);
  if (data.crashed) lines.push(`${data.crashed.app} ${data.crashed.not_responding ? "stopped answering" : "crashed"}: ${data.crashed.what}`);
  return lines.join("\n");
}

/** The text of any answer of the daemon that has no class of its own. */
export function textOf(method: string, data: any): string {
  if (data?.observation) {
    if (Array.isArray(data.steps)) return [...data.steps.map((s: Json) => `ok ${s.summary}`), data.observation.text].filter(Boolean).join("\n");
    return actionText(data);
  }
  if (method === "page") return [`page "${data.title}" ${data.url}`, data.text].join("\n");
  if (method === "notifications") return data.lines.length ? data.lines.join("\n") : "no notifications";
  if (typeof data?.summary === "string") return `ok ${data.summary}`;
  if (typeof data?.text === "string") return data.text;
  const json = JSON.stringify(data);
  return json === "{}" ? "ok" : json;
}

export function devicesOf(data: any): Devices {
  const devices: Device[] = (Array.isArray(data) ? data : []).map((d: Json) => ({
    id: d.id,
    model: d.model,
    os: d.os,
    tier: d.tier,
    capabilities: d.capabilities,
    leasedBy: d.leased_by ?? null,
    leaseIdleS: d.lease_idle_s ?? null,
    connected: d.connected ?? false,
  }));
  const text = Array.isArray(data) ? devices.map((d) => `${d.id}  ${d.model}  ${d.os}${d.leasedBy ? `  held by ${d.leasedBy}` : ""}`).join("\n") : textOf("boot", data);
  return new Devices(text, data, devices);
}

export function appsOf(method: string, data: any): Apps {
  if (!Array.isArray(data)) return new Apps(textOf(method, data), data, []);
  return new Apps(data.map((a: Json) => `${a.name}  ${a.id}`).join("\n"), data, data as App[]);
}

export function logsOf(data: Json): Logs {
  const text = [data.output, data.crash ? `crash:\n${data.crash}` : ""].filter(Boolean).join("\n");
  return new Logs(text, data, data.app ?? null, data.output ?? "", data.omitted ?? 0, data.crash ?? null);
}

export function shellOf(data: Json): ShellReply {
  const text = [data.output, `exit ${data.exit}${data.timed_out ? " (timed out)" : ""}`].filter(Boolean).join("\n");
  return new ShellReply(text, data, data.exit, data.stdout ?? "", data.stderr ?? "", data.timed_out, data.ms, data.omitted);
}

function validImage(ref: Json): boolean {
  return typeof ref?.sha256 === "string" && /^[0-9a-f]{64}$/.test(ref.sha256)
    && Number.isInteger(ref.width) && ref.width > 0 && Number.isInteger(ref.height) && ref.height > 0;
}

function validPicture(p: Json): boolean {
  switch (p?.state) {
    case "ready": return validImage(p.before) && validImage(p.after);
    case "pending":
    case "unchanged":
    case "withheld": return true;
    case "unavailable": return typeof p.reason === "string";
    default: return false;
  }
}

const point = (p: Json) => Number.isFinite(p?.x) && Number.isFinite(p?.y);

export function evidenceOf(id: string, data: Json): Evidence {
  const a = data?.action;
  if (data?.id !== id || typeof data.session !== "string" || !(data.device === null || typeof data.device === "string")
    || typeof a?.kind !== "string" || typeof a.ok !== "boolean"
    || (a.changed !== undefined && typeof a.changed !== "boolean")
    || (a.settled !== undefined && typeof a.settled !== "boolean")
    || (a.at !== undefined && !point(a.at))
    || (a.path !== undefined && !(Array.isArray(a.path) && a.path.every(point)))
    || !Array.isArray(data.pictures) || !data.pictures.every(validPicture)) {
    throw new ServerError("Invalid action evidence from the daemon");
  }
  return new Evidence(data, id, data.session, data.device, a, data.pictures);
}

export function screenshotOf(data: Json, text?: string): Screenshot {
  const { data_b64, ...rest } = data;
  let line = `${data.width}x${data.height} at scale ${data.scale}`;
  if (data.origin) line += `, top left at screen point ${data.origin.x},${data.origin.y}: add it to a pixel for \`tap x,y\``;
  if (data.marks != null) line += `, ${data.marks} marked elements`;
  if (Array.isArray(data.unlabeled)) line += `, unlabeled: ${data.unlabeled.map((r: string) => `@${r}`).join(" ") || "none"}`;
  return new Screenshot(text ?? line, rest, data_b64 ? Buffer.from(data_b64, "base64") : null, data.width ?? 0, data.height ?? 0);
}
