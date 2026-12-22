#!/usr/bin/env python3
import copy
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from agent_session import REPO, guard

LOCAL = {"taste-skill", "prep", "idea", "superpowers", "frontend-design"}


def main():
    inits = []
    for f in sorted((REPO / "gallery").glob("*/*/session/transcript.jsonl")):
        with open(f) as fh:
            for line in fh:
                e = json.loads(line)
                if e.get("type") == "system" and e.get("subtype") == "init":
                    inits.append((f, e))
                    break
    if not inits:
        sys.exit("no gallery transcripts with an init event")
    fails = 0
    for f, e in inits:
        v = guard(e, local=LOCAL)
        if v:
            fails += 1
            print("FAIL clean run flagged", f, v)
    base = inits[0][1]
    cases = {
        "extra MCP server": lambda e: e["mcp_servers"].append({"name": "notion", "status": "connected"}),
        "no MCP server": lambda e: e.__setitem__("mcp_servers", []),
        "failed underpaint server": lambda e: e["mcp_servers"][0].__setitem__("status", "failed"),
        "foreign tool": lambda e: e["tools"].append("Bash"),
        "user plugin": lambda e: e["plugins"].append({"name": "superpowers", "path": "/x", "source": "superpowers@claude-plugins-official"}),
        "cc-plugin name not builtin": lambda e: e["plugins"].append({"name": "cc-plugin-x", "path": "/x", "source": "cc-plugin-x@market"}),
        "user skill": lambda e: e["skills"].append("taste-skill"),
        "unknown skill": lambda e: e["skills"].append("brand-new-skill"),
        "plugin skill": lambda e: e["skills"].append("superpowers:brainstorming"),
        "no skills list": lambda e: e.pop("skills"),
        "no plugins list": lambda e: e.pop("plugins"),
        "user agent": lambda e: e["agents"].append("idea-evaluator:judge"),
        "user command": lambda e: e["slash_commands"].append("idea"),
        "plugin command": lambda e: e["slash_commands"].append("superpowers:brainstorm"),
    }
    for name, mutate in cases.items():
        e = copy.deepcopy(base)
        mutate(e)
        v = guard(e, local=LOCAL)
        if not v:
            fails += 1
            print("FAIL not caught:", name)
        else:
            print(f"ok  {name}: {v}")
    v = guard(None)
    if not v:
        fails += 1
        print("FAIL missing init not caught")
    bench = copy.deepcopy(base)
    bench["mcp_servers"] = [{"name": "figcraft", "status": "connected"}]
    bench["tools"] = ["mcp__figcraft__run", "ListMcpResourcesTool"]
    if guard(bench, server="figcraft", extra_tools=("ListMcpResourcesTool",), local=LOCAL):
        fails += 1
        print("FAIL clean bench arm flagged")
    if not guard(bench, local=LOCAL):
        fails += 1
        print("FAIL bench arm passed the underpaint guard")
    print(f"{len(inits)} gallery inits clean, {len(cases) + 3} bad cases checked, {fails} failures")
    sys.exit(1 if fails else 0)


if __name__ == "__main__":
    main()
