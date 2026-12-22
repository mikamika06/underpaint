#!/usr/bin/env python3
import argparse
import html
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
PRODUCTS = [
    ("kestrel", "Kestrel", "Banking, iPhone, dark", ["home", "insights", "send"]),
    ("hum", "Hum", "Music player, iPhone", ["now-playing", "home", "album"]),
    ("tally", "Tally", "Subscription analytics, desktop 1440", ["overview", "customers", "billing"]),
    ("slate", "Slate", "Landing page, web 1440", ["hero", "features", "pricing"]),
]


def sh(cmd):
    return subprocess.run(cmd, capture_output=True, text=True)


def screens_of(binary, doc):
    r = sh([str(binary), "check", str(doc), "--json"])
    try:
        return [x["screen"] for x in json.loads(r.stdout)]
    except (json.JSONDecodeError, KeyError, TypeError):
        return []


def attempts(screen_dir):
    return sorted(p for p in screen_dir.glob("session*") if (p / "session.json").exists())


def final_session(screen_dir):
    s = screen_dir / "session"
    return s if (s / "session.json").exists() else None


def doc_of(session):
    docs = sorted((session / "doc").rglob("*.up")) if (session / "doc").exists() else []
    return docs[0] if docs else None


def collect(binary, gallery):
    out = []
    for key, title, kind, screens in PRODUCTS:
        prev = []
        items = []
        for s in screens:
            d = gallery / key / s
            sess = final_session(d)
            if not sess:
                continue
            meta = json.loads((sess / "session.json").read_text())
            doc = doc_of(sess)
            names = screens_of(binary, doc) if doc else []
            new = [n for n in names if n not in prev] or names[-1:]
            prev = names
            st = meta.get("stats", {})
            res = st.get("result", {})
            items.append({
                "key": s,
                "dir": d,
                "session": sess,
                "doc": doc,
                "screens": new,
                "prompt": meta.get("prompt", ""),
                "follow_up": meta.get("follow_up", False),
                "wall_s": meta.get("wall_s"),
                "turns": res.get("num_turns"),
                "tool_calls": st.get("tool_calls"),
                "tool_counts": st.get("tool_counts", {}),
                "tool_errors": st.get("tool_errors"),
                "cost": res.get("total_cost_usd"),
                "model": st.get("init", {}).get("model"),
                "attempts": len(attempts(d)),
            })
        if items:
            out.append({"key": key, "title": title, "kind": kind, "items": items})
    return out


def render_screens(binary, gallery, data):
    for p in data:
        for it in p["items"]:
            img = it["dir"] / "screen.png"
            names = ",".join(it["screens"])
            if it["doc"] and names:
                tmp = it["dir"] / ".render.up"
                shutil.copy2(it["doc"], tmp)
                r = sh([str(binary), "render", str(tmp), "--screen", names, "--scale", "2", "-o", str(img)] if len(it["screens"]) == 1 else [str(binary), "render", str(tmp), "--page", "--screen", names, "--scale", "2", "-o", str(img)])
                tmp.unlink()
                if r.returncode != 0:
                    print(f"render {p['key']}/{it['key']}: {r.stderr.strip()}", file=sys.stderr)
            it["image"] = img if img.exists() else None


def rel(path, base):
    return str(Path(path).resolve().relative_to(base.resolve()))


def fmt_s(s):
    if s is None:
        return "?"
    s = float(s)
    return f"{s:.0f} s" if s < 90 else f"{s / 60:.1f} min"


def page(gallery, data):
    esc = html.escape
    cards = []
    for p in data:
        rows = []
        for it in p["items"]:
            img = rel(it["image"], gallery) if it.get("image") else ""
            sess = rel(it["session"], gallery)
            extra = []
            edit = it["dir"] / "edit"
            if (edit / "after.png").exists():
                extra.append(f'<a href="{esc(rel(edit / "before.png", gallery))}">before</a> / <a href="{esc(rel(edit / "after.png", gallery))}">after</a> hand edit')
            for target in ("html", "react"):
                run = it["dir"] / "export" / target / "index.html"
                if run.exists():
                    extra.append(f'<a href="{esc(rel(run, gallery))}">run the {target}</a>')
            diff = it["dir"] / "export" / "diff.json"
            if diff.exists():
                try:
                    dd = json.loads(diff.read_text())
                    extra.append(" · ".join(f"{k} {v:.1f}% pixels differ" for k, v in dd.items() if isinstance(v, (int, float))))
                except json.JSONDecodeError:
                    pass
            tools = ", ".join(f"{k.split('__')[-1]} {v}" for k, v in sorted(it["tool_counts"].items()))
            rows.append(f"""
      <figure class="shot">
        <a href="{esc(img)}"><img src="{esc(img)}" alt="{esc(p['title'])} {esc(', '.join(it['screens']))}" loading="lazy"></a>
        <figcaption>
          <p class="prompt">{"↳ " if it["follow_up"] else ""}“{esc(it['prompt'])}”</p>
          <p class="nums">{fmt_s(it['wall_s'])} · {it['turns']} turns · {it['tool_calls']} tool calls · {it['attempts']} attempt{'s' if it['attempts'] != 1 else ''}{f" · ${it['cost']:.2f}" if it['cost'] else ''}</p>
          <p class="tools">{esc(tools)}</p>
          <p class="links"><a href="editor/index.html?doc={esc(p['key'])}">open in editor</a> · <a href="{esc(sess)}/transcript.md">transcript</a>{' · ' + ' · '.join(extra) if extra else ''}</p>
        </figcaption>
      </figure>""")
        cards.append(f"""
  <section class="product">
    <header><h2>{esc(p['title'])}</h2><span>{esc(p['kind'])}</span></header>
    <div class="row">{''.join(rows)}
    </div>
  </section>""")
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Underpaint gallery</title>
<style>
:root{{--ink:#16161A;--muted:#6B6B73;--line:#E4E4E8;--bg:#F4F4F6}}
*{{box-sizing:border-box}}
body{{margin:0;background:var(--bg);color:var(--ink);font:15px/1.5 Inter,ui-sans-serif,system-ui,-apple-system,sans-serif}}
main{{max-width:1440px;margin:0 auto;padding:48px 32px 96px}}
h1{{font-size:40px;letter-spacing:-1px;margin:0 0 8px}}
.lede{{color:var(--muted);max-width:720px;margin:0 0 40px}}
.product{{margin:0 0 56px}}
.product header{{display:flex;align-items:baseline;gap:12px;margin:0 0 16px}}
.product h2{{font-size:24px;margin:0;letter-spacing:-.4px}}
.product header span{{color:var(--muted)}}
.row{{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:24px}}
.shot{{margin:0;background:#fff;border:1px solid var(--line);border-radius:16px;overflow:hidden;display:flex;flex-direction:column}}
.shot img{{display:block;width:100%;height:440px;object-fit:contain;background:#E9E9EC}}
figcaption{{padding:14px 16px 16px;font-size:13px}}
figcaption p{{margin:0 0 6px}}
.prompt{{font-size:14px}}
.nums{{color:var(--ink);font-variant-numeric:tabular-nums}}
.tools,.links{{color:var(--muted)}}
a{{color:#3A3AD9;text-decoration:none}}
a:hover{{text-decoration:underline}}
</style>
</head>
<body>
<main>
  <h1>Underpaint gallery</h1>
  <p class="lede">Every screen here was designed by Claude Code in a real headless session that had only the Underpaint MCP tools and the prompt shown. Times, turns and tool calls are from that session's transcript; attempts counts every run of that prompt, kept beside it.</p>{''.join(cards)}
</main>
</body>
</html>
"""


def main():
    ap = argparse.ArgumentParser(description="Render the gallery screens and write gallery/index.html")
    ap.add_argument("--bin", default=str(Path.home() / "underpaint-bin/underpaint"))
    ap.add_argument("--gallery", default=str(REPO / "gallery"))
    ap.add_argument("--no-render", action="store_true")
    a = ap.parse_args()
    gallery = Path(a.gallery).resolve()
    data = collect(Path(a.bin), gallery)
    if not a.no_render:
        render_screens(Path(a.bin), gallery, data)
    else:
        for p in data:
            for it in p["items"]:
                img = it["dir"] / "screen.png"
                it["image"] = img if img.exists() else None
    docs = gallery / "docs"
    docs.mkdir(exist_ok=True)
    for p in data:
        last = p["items"][-1]
        if last["doc"]:
            text = last["doc"].read_text()
            if not text.startswith("// about:"):
                text = f"// about: {p['title']}, {p['kind']}\n" + text
            (docs / f"{p['key']}.up").write_text(text)
    (gallery / "index.html").write_text(page(gallery, data))
    summary = [{"product": p["key"], "screen": it["key"], "screens": it["screens"], "wall_s": it["wall_s"], "turns": it["turns"], "tool_calls": it["tool_calls"], "attempts": it["attempts"], "cost": it["cost"]} for p in data for it in p["items"]]
    (gallery / "summary.json").write_text(json.dumps(summary, indent=2))
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
