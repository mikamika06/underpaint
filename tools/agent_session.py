#!/usr/bin/env python3
import argparse
import base64
import datetime
import json
import os
import re
import shutil
import signal
import subprocess
import urllib.request
import sys
import tempfile
import threading
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
WORK_BASE = Path(tempfile.gettempdir()) / "underpaint-sessions"
PROMPT_SUFFIX = "Use only the Underpaint tools (mcp__underpaint__*) for this. Work in the current folder."
DISALLOWED = ["Bash", "Write", "Edit", "MultiEdit", "NotebookEdit", "WebFetch", "WebSearch", "Task", "Agent"]


def slug(s):
    s = re.sub(r"[^A-Za-z0-9._-]+", "-", s.strip()).strip("-").lower()
    return s or "untitled"


def find_binary(arg):
    if arg:
        p = Path(arg).expanduser().resolve()
        if not p.exists():
            sys.exit(f"underpaint binary not found: {p}")
        return p
    for c in [REPO / "target" / "release" / "underpaint", Path(os.environ.get("CARGO_TARGET_DIR", "/nonexistent")) / "release" / "underpaint"]:
        if c.exists():
            return c.resolve()
    w = shutil.which("underpaint")
    if w:
        return Path(w).resolve()
    sys.exit("no underpaint binary; pass --bin")


def find_claude(arg):
    if arg:
        w = shutil.which(arg) if os.sep not in arg else arg
        if not w or not Path(w).expanduser().exists():
            sys.exit(f"claude not found: {arg}")
        return Path(w).expanduser().resolve()
    real = Path.home() / ".local" / "bin" / "claude"
    if real.exists():
        return real.resolve()
    w = shutil.which("claude")
    if not w:
        sys.exit("claude not found; pass --claude")
    return Path(w).resolve()


BUILTIN_SKILLS = frozenset([
    "batch", "claude-api", "claude-approvals", "code-review", "dataviz", "debug", "deep-research", "design-sync",
    "doctor", "eval-builder", "fewer-permission-prompts", "loop", "plugin-authoring", "run", "run-skill-generator",
    "schedule", "simplify", "update-config", "verify", "workflow-authoring",
])
BUILTIN_AGENTS = frozenset(["claude", "Explore", "general-purpose", "Plan", "statusline-setup", "web-fetch", "claude-code-guide"])

GUARD_RULES = [
    "the only MCP server is the arm's server (underpaint for the gallery)",
    "every tool is mcp__<server>__* or one of the run's named built-in tools",
    "every plugin is a Claude Code built-in: named cc-plugin-* and sourced @builtin",
    "every skill is one of the Claude Code built-in skills listed in BUILTIN_SKILLS",
    "every agent is a Claude Code built-in agent",
    "no skill, slash command or agent is namespaced (plugin:name) or named like anything in ~/.claude/skills, commands, agents or installed plugins",
]


def local_names(home=None):
    h = Path(home or Path.home()) / ".claude"
    names = set()
    for d in (h / "skills", h / "commands", h / "agents"):
        if d.is_dir():
            for p in d.iterdir():
                names.add(p.stem)
    try:
        plugins = json.loads((h / "plugins" / "installed_plugins.json").read_text()).get("plugins", {})
        names |= {str(k).split("@")[0] for k in plugins}
    except (OSError, json.JSONDecodeError, AttributeError):
        pass
    return names


def _name(v):
    return str(v.get("name") if isinstance(v, dict) else v)


def guard(init, server="underpaint", extra_tools=(), local=None):
    if not init:
        return ["no init event"]
    local = local_names() if local is None else set(local)
    bad = []
    servers = init.get("mcp_servers")
    if not isinstance(servers, list) or not servers:
        bad.append("init lists no MCP servers")
    for sv in servers or []:
        n = _name(sv)
        if n != server:
            bad.append(f"MCP server {n}")
        elif isinstance(sv, dict) and sv.get("status") in ("failed", "needs-auth"):
            bad.append(f"MCP server {n} is {sv.get('status')}")
    for t in init.get("tools") or []:
        if not str(t).startswith(f"mcp__{server}__") and str(t) not in extra_tools:
            bad.append(f"tool {t}")
    plugins = init.get("plugins")
    if not isinstance(plugins, list):
        bad.append("init has no plugins list")
    for pl in plugins or []:
        n = _name(pl)
        src = str(pl.get("source", "")) if isinstance(pl, dict) else ""
        if not n.startswith("cc-plugin-") or (isinstance(pl, dict) and not src.endswith("@builtin")):
            bad.append(f"plugin {n}" + (f" ({src})" if src else ""))
    skills = init.get("skills")
    if not isinstance(skills, list):
        bad.append("init has no skills list")
    for s in skills or []:
        n = _name(s)
        if n not in BUILTIN_SKILLS or ":" in n or n in local:
            bad.append(f"skill {n}")
    for a in init.get("agents") or []:
        n = _name(a)
        if n not in BUILTIN_AGENTS or ":" in n or n in local:
            bad.append(f"agent {n}")
    for c in init.get("slash_commands") or []:
        n = _name(c)
        if ":" in n or (n in local and n not in BUILTIN_SKILLS):
            bad.append(f"slash command {n}")
    return bad


def run_claude(cmd, cwd, env, timeout, transcript_path, timing_path, guard_kw=None, stop_after_init=False):
    guard_kw = guard_kw or {}
    t0 = time.time()
    checked = {"seen": False, "violations": []}
    proc = subprocess.Popen(cmd, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, bufsize=1)
    err_lines = []

    def pump_err():
        for line in proc.stderr:
            err_lines.append(line)

    th = threading.Thread(target=pump_err, daemon=True)
    th.start()
    timed_out = False
    killer = threading.Timer(timeout, lambda: proc.kill())
    killer.start()
    with open(transcript_path, "w") as tf, open(timing_path, "w") as tm:
        for i, line in enumerate(proc.stdout):
            tf.write(line)
            tf.flush()
            tm.write(f"{i}\t{time.time() - t0:.3f}\n")
            if not checked["seen"] and '"init"' in line:
                try:
                    ev = json.loads(line)
                except json.JSONDecodeError:
                    ev = {}
                if ev.get("type") == "system" and ev.get("subtype") == "init":
                    checked["seen"] = True
                    checked["violations"] = guard(ev, **guard_kw)
                    if checked["violations"] or stop_after_init:
                        proc.kill()
    proc.wait()
    if killer.is_alive():
        killer.cancel()
    else:
        timed_out = True
    th.join(timeout=5)
    if not checked["seen"]:
        checked["violations"] = guard(None, **guard_kw)
    return proc.returncode, time.time() - t0, "".join(err_lines), timed_out, checked["violations"]


def load_events(path):
    out = []
    with open(path) as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                out.append(json.loads(line))
            except json.JSONDecodeError:
                out.append({"type": "unparsed", "raw": line[:500]})
    return out


def short(v, n=300):
    s = v if isinstance(v, str) else json.dumps(v, ensure_ascii=False)
    s = s.replace("\n", "\\n")
    return s if len(s) <= n else s[:n] + f"... ({len(s)} chars)"


def analyse(events, seen_dir):
    init = next((e for e in events if e.get("type") == "system" and e.get("subtype") == "init"), {})
    result = next((e for e in reversed(events) if e.get("type") == "result"), {})
    calls = []
    by_id = {}
    assistant_turns = 0
    texts = []
    md = []
    images = 0
    names = []
    for e in events:
        t = e.get("type")
        if t == "assistant":
            assistant_turns += 1
            for b in e.get("message", {}).get("content", []) or []:
                if b.get("type") == "text" and b.get("text", "").strip():
                    texts.append(b["text"])
                    md.append(f"**assistant:** {b['text'].strip()}\n")
                elif b.get("type") == "tool_use":
                    c = {"id": b.get("id"), "name": b.get("name"), "input": b.get("input"), "is_error": None, "images": 0, "result_chars": 0}
                    calls.append(c)
                    by_id[c["id"]] = c
                    inp = dict(b.get("input") or {})
                    if "text" in inp and isinstance(inp["text"], str) and len(inp["text"]) > 400:
                        md.append(f"**call {b.get('name')}** `{short({k: v for k, v in inp.items() if k != 'text'})}`\n\n```\n{inp['text']}\n```\n")
                    else:
                        md.append(f"**call {b.get('name')}** `{short(inp, 600)}`\n")
                elif b.get("type") == "thinking" and b.get("thinking", "").strip():
                    md.append(f"_thinking:_ {short(b['thinking'], 800)}\n")
        elif t == "user":
            content = e.get("message", {}).get("content", [])
            if not isinstance(content, list):
                continue
            for b in content:
                if b.get("type") != "tool_result":
                    continue
                c = by_id.get(b.get("tool_use_id"))
                parts = b.get("content")
                if isinstance(parts, str):
                    parts = [{"type": "text", "text": parts}]
                parts = parts or []
                txt = "\n".join(p.get("text", "") for p in parts if p.get("type") == "text")
                imgs = [p for p in parts if p.get("type") == "image"]
                if c is not None:
                    c["is_error"] = bool(b.get("is_error"))
                    c["images"] = len(imgs)
                    c["result_chars"] = len(txt)
                    c["result_head"] = txt[:600]
                label = c["name"] if c else "?"
                md.append(f"> **result{' (error)' if b.get('is_error') else ''}** {label}: {short(txt, 1200)}" + (f" [+{len(imgs)} image]" if imgs else "") + "\n")
                for im in imgs:
                    src = im.get("source", {})
                    data = src.get("data")
                    if data:
                        images += 1
                        name = f"{images:02d}-{slug(label.split('__')[-1])}.png"
                        names.append(name)
                        try:
                            (seen_dir / name).write_bytes(base64.b64decode(data))
                            md.append(f"![seen {name}](seen/{name})\n")
                        except Exception:
                            pass
    counts = {}
    for c in calls:
        counts[c["name"]] = counts.get(c["name"], 0) + 1
    usage = result.get("usage", {}) or {}
    return {
        "init": {k: init.get(k) for k in ["model", "claude_code_version", "tools", "mcp_servers", "permissionMode", "cwd", "slash_commands", "skills", "plugins", "apiKeySource", "output_style"] if k in init},
        "result": {k: result.get(k) for k in ["subtype", "is_error", "num_turns", "duration_ms", "duration_api_ms", "total_cost_usd", "result", "session_id", "permission_denials", "modelUsage"] if k in result},
        "usage": usage,
        "assistant_messages": assistant_turns,
        "tool_calls": len(calls),
        "tool_counts": counts,
        "tool_errors": sum(1 for c in calls if c["is_error"]),
        "images_seen": images,
        "calls": [{k: (short(v, 2000) if k == "input" else v) for k, v in c.items()} for c in calls],
        "final_text": texts[-1] if texts else "",
    }, "\n".join(md), names


def strip_images(path, events, names):
    n = 0
    with open(path, "w") as f:
        for e in events:
            if e.get("type") == "user":
                content = e.get("message", {}).get("content", [])
                if isinstance(content, list):
                    for b in content:
                        parts = b.get("content") if isinstance(b, dict) else None
                        if isinstance(parts, list):
                            for p in parts:
                                if p.get("type") == "image" and p.get("source", {}).get("data"):
                                    n += 1
                                    p["source"] = {"type": "file", "saved_as": "seen/" + (names[n - 1] if n <= len(names) else "?"), "b64_chars": len(p["source"]["data"])}
                extra = e.get("tool_use_result")
                parts = extra.get("content") if isinstance(extra, dict) else extra
                if isinstance(parts, list):
                    for p in parts:
                        if isinstance(p, dict) and p.get("type") == "image" and isinstance(p.get("source"), dict) and p["source"].get("data"):
                            p["source"] = {"type": "file", "b64_chars": len(p["source"]["data"]), "note": "same image as in message.content"}
            f.write(json.dumps(e, ensure_ascii=False) + "\n")


def stop_servers(base, binary):
    found = []
    d = Path(tempfile.gettempdir()) / "underpaint-servers"
    real_base = os.path.realpath(str(base))
    for f in sorted(d.glob("*.json")):
        try:
            v = json.loads(f.read_text())
        except (OSError, json.JSONDecodeError):
            continue
        if not os.path.realpath(v.get("root", "")).startswith(real_base):
            continue
        port, pid = v.get("port"), int(v.get("pid", 0))
        probe = {}
        for path in ("/api/info", "/", f"/api/render?path={urllib.request.quote(next(iter(sorted(Path(v['root']).glob('*.up'))), Path('x')).name)}"):
            try:
                with urllib.request.urlopen(f"http://127.0.0.1:{port}{path}", timeout=5) as r:
                    probe[path.split("?")[0]] = {"status": r.status, "type": r.headers.get("Content-Type"), "bytes": len(r.read())}
            except Exception as e:
                probe[path.split("?")[0]] = {"error": str(e)[:200]}
        cmdline = subprocess.run(["ps", "-p", str(pid), "-o", "command="], capture_output=True, text=True).stdout.strip()
        stopped = False
        if cmdline.startswith(str(binary)) and " open " in cmdline:
            try:
                os.kill(pid, signal.SIGTERM)
                stopped = True
            except OSError:
                pass
        try:
            f.unlink()
        except OSError:
            pass
        found.append({"port": port, "pid": pid, "probe": probe, "stopped": stopped})
    return found


def mcp_stats(log_path):
    if not log_path.exists():
        return {}
    rows = []
    for line in log_path.read_text().splitlines():
        try:
            rows.append(json.loads(line))
        except json.JSONDecodeError:
            pass
    tools = [r for r in rows if r.get("tool")]
    methods = {}
    for r in rows:
        m = r.get("method") or r.get("notification")
        methods[m] = methods.get(m, 0) + 1
    init = next((r for r in rows if r.get("method") == "initialize"), None)
    return {
        "requests": len(rows),
        "methods": methods,
        "protocol": init.get("detail") if init else "modern (no initialize)",
        "tool_ms_total": round(sum(r.get("ms", 0) for r in tools), 1),
        "tool_ms_max": round(max([r.get("ms", 0) for r in tools] or [0]), 1),
        "tool_calls": [{"tool": r["tool"], "ms": r.get("ms"), "is_error": r.get("detail", {}).get("is_error"), "images": r.get("detail", {}).get("images"), "text_bytes": r.get("detail", {}).get("text_bytes"), "image_b64_bytes": r.get("detail", {}).get("image_b64_bytes")} for r in tools],
    }


def render_outputs(binary, work, out_dir):
    docs = sorted(p for p in work.rglob("*.up") if ".underpaint" not in p.parts)
    produced = []
    for p in docs:
        rel = p.relative_to(work)
        dst = out_dir / "doc" / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(p, dst)
        stem = slug(str(rel.with_suffix("")))
        board = out_dir / "renders" / f"{stem}-board.png"
        board.parent.mkdir(parents=True, exist_ok=True)
        r1 = subprocess.run([str(binary), "render", str(p), "--page", "--scale", "2", "-o", str(board)], capture_output=True, text=True)
        r2 = subprocess.run([str(binary), "render", str(p), "--scale", "2", "-o", str(out_dir / "renders" / f"{stem}.png")], capture_output=True, text=True)
        r3 = subprocess.run([str(binary), "check", str(p), "--json"], capture_output=True, text=True)
        (out_dir / "renders" / f"{stem}.check.json").write_text(r3.stdout or r3.stderr)
        produced.append({"doc": str(rel), "board": r1.stdout.strip() or r1.stderr.strip(), "screens": r2.stdout.strip() or r2.stderr.strip(), "check_exit": r3.returncode})
    for p in sorted(work.rglob("*")):
        if p.is_file() and p.suffix.lower() in (".png", ".svg", ".html") and "export" not in p.parts:
            dst = out_dir / "agent-files" / p.relative_to(work)
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(p, dst)
    return produced


def main():
    ap = argparse.ArgumentParser(description="Run Claude Code headless with only the Underpaint MCP server and record the session.")
    ap.add_argument("--product", required=True)
    ap.add_argument("--screen", required=True)
    g = ap.add_mutually_exclusive_group(required=True)
    g.add_argument("--prompt")
    g.add_argument("--prompt-file")
    ap.add_argument("--model", default="opus")
    ap.add_argument("--effort", default=None)
    ap.add_argument("--bin", default=None)
    ap.add_argument("--gallery", default=str(REPO / "gallery"))
    ap.add_argument("--timeout-min", type=float, default=25)
    ap.add_argument("--max-budget-usd", type=float, default=None)
    ap.add_argument("--no-suffix", action="store_true")
    ap.add_argument("--claude", default=None, help="Claude Code binary; default ~/.local/bin/claude (not a shim on PATH)")
    ap.add_argument("--work-base", default=str(WORK_BASE), help="parent of the per-product work folders")
    ap.add_argument("--follow-up", action="store_true", help="continue the product's last session in the same folder and conversation")
    ap.add_argument("--tools", default="", help="built-in Claude Code tools to keep, e.g. 'Read,ToolSearch'; default none")
    ap.add_argument("--guard-only", action="store_true", help="start the session, check its init event against the guard, stop it and write nothing")
    a = ap.parse_args()

    binary = find_binary(a.bin)
    claude = find_claude(a.claude)
    claude_version = subprocess.run([str(claude), "--version"], capture_output=True, text=True).stdout.strip()
    prompt = a.prompt if a.prompt is not None else Path(a.prompt_file).read_text().strip()
    full_prompt = prompt if a.no_suffix else f"{prompt}\n\n{PROMPT_SUFFIX}"
    if a.guard_only:
        probe = Path(tempfile.mkdtemp(prefix="underpaint-guard-"))
        a.gallery = str(probe / "gallery")
        a.work_base = str(probe / "work")
        a.follow_up = False
    out_dir = Path(a.gallery).expanduser().resolve() / slug(a.product) / slug(a.screen) / "session"
    if out_dir.exists():
        stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
        shutil.move(str(out_dir), str(out_dir.parent / f"session-{stamp}"))
    out_dir.mkdir(parents=True)
    (out_dir / "seen").mkdir()
    base = Path(a.work_base).expanduser() / slug(a.product)
    state_file = base / "state.json"
    state = json.loads(state_file.read_text()) if state_file.exists() else {}
    resume_id = None
    if a.follow_up:
        resume_id = state.get("session_id")
        if not resume_id or not (base / "work").exists():
            sys.exit(f"--follow-up: no earlier session for {a.product} in {base}")
    elif base.exists():
        stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
        shutil.move(str(base), str(base.parent / f"{slug(a.product)}-{stamp}"))
    work = base / "work"
    work.mkdir(parents=True, exist_ok=True)
    mcp_log = out_dir / "mcp-log.jsonl"
    mcp_cfg = base / "mcp.json"
    mcp_cfg.write_text(json.dumps({"mcpServers": {"underpaint": {"command": str(binary), "args": ["mcp", "--log", str(mcp_log)]}}}, indent=2))
    cmd = [
        str(claude), "-p", full_prompt,
        "--output-format", "stream-json", "--verbose",
        "--model", a.model,
        "--setting-sources", "",
        "--strict-mcp-config", "--mcp-config", str(mcp_cfg),
        "--tools", a.tools,
        "--allowedTools", "mcp__underpaint__*",
        "--disallowedTools", *DISALLOWED,
        "--permission-prompts", "none",
    ]
    if resume_id:
        cmd += ["--resume", resume_id]
    if a.effort:
        cmd += ["--effort", a.effort]
    if a.max_budget_usd:
        cmd += ["--max-budget-usd", str(a.max_budget_usd)]
    env = dict(os.environ)
    for k in list(env):
        if k.startswith("CLAUDE_CODE_") or k in ("CLAUDECODE", "CLAUDE_PROJECT_DIR"):
            env.pop(k, None)
    env["CLAUDE_CODE_DISABLE_CLAUDE_MDS"] = "1"
    started = datetime.datetime.now(datetime.timezone.utc).isoformat()
    code, wall, stderr, timed_out, violations = run_claude(cmd, work, env, a.timeout_min * 60, out_dir / "transcript.jsonl", out_dir / "timing.tsv", {"extra_tools": tuple(t for t in a.tools.split(",") if t)}, stop_after_init=a.guard_only)
    if a.guard_only:
        stop_servers(base, binary)
        shutil.rmtree(probe, ignore_errors=True)
        print(json.dumps({"guard_ok": not violations, "violations": violations, "claude_version": claude_version}, indent=2))
        sys.exit(3 if violations else 0)
    (out_dir / "stderr.txt").write_text(stderr)
    events = load_events(out_dir / "transcript.jsonl")
    stats, md, seen_names = analyse(events, out_dir / "seen")
    strip_images(out_dir / "transcript.jsonl", events, seen_names)
    produced = render_outputs(binary, work, out_dir)
    servers = stop_servers(base, binary)
    sid = stats["result"].get("session_id") or next((e.get("session_id") for e in events if e.get("session_id")), None)
    if sid and code == 0 and not violations:
        state_file.write_text(json.dumps({"session_id": sid, "last_screen": a.screen, "screens": state.get("screens", []) + [a.screen] if a.follow_up else [a.screen]}, indent=2))
    version = subprocess.run([str(binary), "version"], capture_output=True, text=True).stdout.strip()
    meta = {
        "product": a.product,
        "screen": a.screen,
        "prompt": prompt,
        "prompt_sent": full_prompt,
        "started_utc": started,
        "wall_s": round(wall, 1),
        "exit_code": code,
        "timed_out": timed_out,
        "guard": {"ok": not violations, "rules": GUARD_RULES, "violations": violations, "on_violation": "the run is stopped when the init event arrives and counts as failed"},
        "follow_up": bool(a.follow_up),
        "resumed_session": resume_id,
        "setup": {
            "claude": str(claude),
            "claude_version": claude_version,
            "argv": [x if x != full_prompt else "<prompt_sent>" for x in cmd],
            "cwd": ("the product's folder from the earlier screens, same conversation (--resume) " if a.follow_up else "fresh empty folder ") + str(work),
            "mcp_config": json.loads(mcp_cfg.read_text()),
            "notes": [
                "--setting-sources '' and CLAUDE_CODE_DISABLE_CLAUDE_MDS=1: no user or project settings, CLAUDE.md, memory, plugin hooks or skills (checked with canary words from the user-level CLAUDE.md)",
                "--strict-mcp-config with only the underpaint server",
                f"--tools '{a.tools}': built-in tools kept" + (" (none: no Bash, Read, Write, Edit, web or subagents)" if not a.tools else ""),
                "--allowedTools mcp__underpaint__* and --disallowedTools " + " ".join(DISALLOWED),
                "--permission-prompts none: anything else is denied, nobody answers prompts",
                "the prompt suffix is in prompt_sent; nothing else is added",
                "claude is the installed binary, not a wrapper on PATH that could add its own settings",
                "session persistence is on so that follow-up screens resume the same conversation",
            ],
        },
        "underpaint": {"binary": str(binary), "version": version},
        "stats": {k: v for k, v in stats.items() if k not in ("calls",)},
        "mcp_server": mcp_stats(mcp_log),
        "outputs": produced,
        "editor_servers": servers,
    }
    (out_dir / "session.json").write_text(json.dumps(meta, indent=2, ensure_ascii=False))
    (out_dir / "calls.json").write_text(json.dumps(stats["calls"], indent=2, ensure_ascii=False))
    r = stats["result"]
    u = stats["usage"]
    head = [
        f"# {a.product} / {a.screen}",
        "",
        f"Prompt: {prompt}",
        "",
        f"Model {stats['init'].get('model')} · Claude Code {stats['init'].get('claude_code_version')} · wall {wall:.0f} s · turns {r.get('num_turns')} · tool calls {stats['tool_calls']} ({', '.join(f'{k.split(chr(95)*2)[-1]} {v}' for k, v in sorted(stats['tool_counts'].items()))}) · tool errors {stats['tool_errors']} · cost ${r.get('total_cost_usd') or 0:.3f}",
        f"Tokens: input {u.get('input_tokens')}, cache write {u.get('cache_creation_input_tokens')}, cache read {u.get('cache_read_input_tokens')}, output {u.get('output_tokens')}",
        "",
    ]
    (out_dir / "transcript.md").write_text("\n".join(head) + md)
    if violations:
        print(json.dumps({"session": str(out_dir), "failed": "guard", "violations": violations}, indent=2))
        sys.exit(3)
    print(json.dumps({"session": str(out_dir), "wall_s": round(wall, 1), "turns": r.get("num_turns"), "tool_calls": stats["tool_calls"], "tool_counts": stats["tool_counts"], "tool_errors": stats["tool_errors"], "cost_usd": r.get("total_cost_usd"), "exit": code, "timed_out": timed_out, "outputs": produced}, indent=2))


if __name__ == "__main__":
    main()
