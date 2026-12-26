import { failure, type Ran } from "./cli.js";
import { ServerError } from "./errors.js";
import type { Args } from "./plan.js";
import { BugReport, ReplayReply } from "./results.js";

/** A command line: its flags, and what goes after `--`. */
export interface Command {
  args: string[];
  after: string[];
}

export const flag = (name: string, value: unknown): string[] => (value === undefined || value === null ? [] : [name, String(value)]);
export const pairs = (name: string, map: unknown): string[] => Object.entries((map as Record<string, string> | undefined) ?? {}).flatMap(([k, v]) => [name, `${k}=${v}`]);
const set = (name: string, value: unknown): string[] => (value ? [name] : []);
function jsonOf(stdout: string): Record<string, any> | null {
  const all = stdout.trim();
  for (const text of [all, all.slice(all.lastIndexOf("\n") + 1)]) {
    try {
      const value = JSON.parse(text);
      if (value && typeof value === "object") return value;
    } catch {}
  }
  return null;
}

function answered(ran: Ran): Record<string, any> {
  if (ran.code !== 0) throw failure(ran);
  const data = jsonOf(ran.stdout);
  if (!data) throw new ServerError(`phonedriver did not answer in JSON: ${ran.stdout.trim().slice(0, 200)}`);
  return data;
}

const seconds = (ms: number) => (ms / 1000).toFixed(1);
const count = (n: number, what: string) => `${n} ${what}${n === 1 ? "" : "s"}`;

function replayText(d: Record<string, any>): string {
  // A replay the binary ran for another command may have printed text, which it hands on as `{"replay": text}`.
  if (typeof d.replay === "string" && d.steps == null) return d.replay.trimEnd();
  if (d.path != null) return `saved ${count(d.steps ?? 0, "step")} to ${d.path}`;
  const ran = `${count(d.steps ?? 0, "step")}${d.devices ? ` on ${count(d.devices, "device")}` : ""} in ${seconds(d.ms ?? 0)} s`;
  const checked = `${d.verified ? `, ${count(d.verified, "typed text")} verified` : ""}${d.asserted ? `, ${count(d.asserted, "assertion")} held` : ""}`;
  return [
    d.arrived ? `arrived at ${JSON.stringify(d.arrived)} · ${ran}${checked}` : `replayed ${ran}${checked}`,
    ...(d.assertions ?? []).map((a: any) => `  step ${a.step}: ${a.summary}`),
    ...(d.latency ?? []).map((l: any) => `  step ${l.step}${l.as ? ` (${l.as})` : ""}: ${l.ms} ms of ${l.within_ms} ms`),
    ...(d.chaos ? [d.chaos] : []),
    ...(d.env ? [d.env.pinned, d.env.after] : []),
  ].join("\n");
}

export const replayCommand = (a: Args): Command => ({
  args: a.save
    ? ["save", "--json"]
    : ["replay", ...flag("--from", a.from), ...pairs("--var", a.vars), ...set("--any-build", a.any_build), ...flag("--screens", a.screens), ...pairs("--as", a.as), "--json"],
  after: [a.file],
});

export function replayReply(ran: Ran): ReplayReply {
  const data = answered(ran);
  return new ReplayReply(replayText(data), data);
}

export const bugCommand = (a: Args): Command => ({
  args: ["bug", ...flag("--output", a.output), ...flag("--last", a.last), ...set("--text", a.text), ...set("--md", a.md), ...(a.text || a.md ? [] : ["--json"])],
  after: [],
});

export function bugReply(ran: Ran, a: Args): BugReport {
  if (a.text || a.md) {
    if (ran.code !== 0) throw failure(ran);
    return new BugReport(ran.stdout.trimEnd(), { steps_path: /^wrote (.+?)\r?$/m.exec(ran.stderr)?.[1] });
  }
  const data = answered(ran);
  return new BugReport(`wrote ${data.path}${data.steps_path ? `\nsteps: ${data.steps} in ${data.steps_path}` : ""}`, data);
}
