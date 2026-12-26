"""The verbs the binary does itself: the command line each runs, and what is made of what it prints."""

from __future__ import annotations

import json
import re
import subprocess
from typing import Any, Dict, List, Mapping, Optional, Tuple

from ._cli import failure
from ._errors import PhonedriverError, ServerError
from ._results import BugReport, ReplayReply

Args = Dict[str, Any]
Command = Tuple[List[str], List[str]]
"""Flags, and what goes after `--`."""
Ran = subprocess.CompletedProcess

def flag(name: str, value: Any) -> List[str]:
    return [] if value is None else [name, str(value)]


def pairs(name: str, values: Optional[Mapping[str, str]]) -> List[str]:
    return [part for k, v in (values or {}).items() for part in (name, f"{k}={v}")]


def _set(name: str, value: Any) -> List[str]:
    return [name] if value else []


def _json(printed: str) -> Optional[Dict[str, Any]]:
    whole = printed.strip()
    for text in (whole, whole[whole.rfind("\n") + 1 :]):
        try:
            value = json.loads(text)
        except ValueError:
            continue
        if isinstance(value, dict):
            return value
    return None


def _answered(ran: "Ran[str]") -> Dict[str, Any]:
    if ran.returncode != 0:
        raise failure(ran)
    data = _json(ran.stdout)
    if data is None:
        raise ServerError(f"phonedriver did not answer in JSON: {ran.stdout.strip()[:200]}")
    return data


def _failed(reason: str, data: Dict[str, Any], screen: Optional[str] = None) -> PhonedriverError:
    return PhonedriverError("failed", reason, data=data, screen=screen)


def _count(n: int, what: str) -> str:
    return f"{n} {what}{'' if n == 1 else 's'}"


def _replay_text(d: Dict[str, Any]) -> str:
    # A replay the binary ran for another command may have printed text, which it hands on as `{"replay": text}`.
    if isinstance(d.get("replay"), str) and d.get("steps") is None:
        return str(d["replay"]).rstrip()
    if d.get("path") is not None:
        return f"saved {_count(d.get('steps') or 0, 'step')} to {d['path']}"
    on = f" on {_count(d['devices'], 'device')}" if d.get("devices") else ""
    ran = f"{_count(d.get('steps') or 0, 'step')}{on} in {(d.get('ms') or 0) / 1000:.1f} s"
    if d.get("verified"):
        ran += f", {_count(d['verified'], 'typed text')} verified"
    if d.get("asserted"):
        ran += f", {_count(d['asserted'], 'assertion')} held"
    lines = [f"arrived at {json.dumps(d['arrived'], ensure_ascii=False)} · {ran}" if d.get("arrived") else f"replayed {ran}"]
    lines += [f"  step {a.get('step')}: {a.get('summary')}" for a in d.get("assertions") or []]
    for l in d.get("latency") or []:
        who = f" ({l['as']})" if l.get("as") else ""
        lines.append(f"  step {l.get('step')}{who}: {l.get('ms')} ms of {l.get('within_ms')} ms")
    if d.get("chaos"):
        lines.append(str(d["chaos"]))
    if d.get("env"):
        lines += [str(d["env"].get("pinned")), str(d["env"].get("after"))]
    return "\n".join(lines)


def replay_command(a: Args) -> Command:
    if a.get("save"):
        return ["save", "--json"], [a["file"]]
    built = [
        "replay",
        *flag("--from", a.get("from")),
        *pairs("--var", a.get("vars")),
        *_set("--any-build", a.get("any_build")),
        *flag("--screens", a.get("screens")),
        *pairs("--as", a.get("as")),
        "--json",
    ]
    return built, [a["file"]]


def replay_reply(ran: "Ran[str]") -> ReplayReply:
    data = _answered(ran)
    return ReplayReply(_replay_text(data), data)


def bug_command(a: Args) -> Command:
    plain = a.get("text") or a.get("md")
    built = [
        "bug",
        *flag("--output", a.get("output")),
        *flag("--last", a.get("last")),
        *_set("--text", a.get("text")),
        *_set("--md", a.get("md")),
        *([] if plain else ["--json"]),
    ]
    return built, []


def bug_reply(ran: "Ran[str]", a: Args) -> BugReport:
    if a.get("text") or a.get("md"):
        if ran.returncode != 0:
            raise failure(ran)
        wrote = re.search(r"^wrote (.+?)\r?$", ran.stderr, re.MULTILINE)
        return BugReport(ran.stdout.rstrip(), {"steps_path": wrote.group(1) if wrote else None})
    data = _answered(ran)
    steps = f"\nsteps: {data.get('steps')} in {data['steps_path']}" if data.get("steps_path") else ""
    return BugReport(f"wrote {data['path']}{steps}", data)
