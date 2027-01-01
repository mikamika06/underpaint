#!/usr/bin/env python3
import argparse
import html
import json
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageChops

REPO = Path(__file__).resolve().parent.parent
PRODUCTS = [
    ("kestrel", "Kestrel", "Banking · iPhone, dark", ["home", "insights", "send"]),
    ("hum", "Hum", "Music player · iPhone", ["now-playing", "home", "album"]),
    ("tally", "Tally", "Subscription analytics · desktop 1440", ["overview", "customers", "billing"]),
    ("slate", "Slate", "Landing page · web 1440", ["hero", "features", "pricing"]),
]


def sh(cmd):
    return subprocess.run(cmd, capture_output=True, text=True)


def screens_of(binary, doc):
    r = sh([str(binary), "check", str(doc), "--json"])
    try:
        v = json.loads(r.stdout)
        return [x["screen"] for x in (v if isinstance(v, list) else [v])]
    except (json.JSONDecodeError, KeyError, TypeError):
        return []


def doc_of(session):
    docs = sorted((session / "doc").rglob("*.up")) if (session / "doc").exists() else []
    return docs[0] if docs else None


def attempts_of(screen_dir):
    return 1 + len([p for p in screen_dir.glob("attempt-*") if (p / "session.json").exists()])


def collect(binary, gallery):
    out = []
    for key, title, kind, screens in PRODUCTS:
        prev = []
        items = []
        for s in screens:
            d = gallery / key / s
            sess = d / "session"
            if not (sess / "session.json").exists():
                continue
            meta = json.loads((sess / "session.json").read_text())
            doc = doc_of(sess)
            names = screens_of(binary, doc) if doc else []
            new = [n for n in names if n not in prev] or names[:1]
            prev = names
            st = meta.get("stats", {})
            res = st.get("result", {})
            items.append({
                "key": s,
                "dir": d,
                "session": sess,
                "doc": doc,
                "frame": new[0] if new else None,
                "others": [n for n in names if new and n != new[0] and (n in new or not [m for m in names if m not in prev])],
                "prompt": meta.get("prompt", ""),
                "follow_up": meta.get("follow_up", False),
                "wall_s": meta.get("wall_s"),
                "turns": res.get("num_turns"),
                "tool_calls": st.get("tool_calls"),
                "tool_counts": st.get("tool_counts", {}),
                "tool_errors": st.get("tool_errors"),
                "cost": res.get("total_cost_usd"),
                "model": st.get("init", {}).get("model"),
                "attempts": attempts_of(d),
            })
        if items:
            out.append({"key": key, "title": title, "kind": kind, "items": items})
    return out


def webp(src, dst, width=None):
    im = Image.open(src).convert("RGB")
    if width and im.width > width:
        im = im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)
    dst.parent.mkdir(parents=True, exist_ok=True)
    im.save(dst, "WEBP", quality=88, method=6)
    return dst


def session_render(it):
    r = it["session"] / "renders"
    stem = it["doc"].stem if it["doc"] else ""
    for c in (r / f"{stem}-{it['frame']}.png", r / f"{stem}.png"):
        if c.exists():
            return c
    return None


def images(it):
    src = session_render(it)
    if src:
        it["image"] = webp(src, it["dir"] / "screen.webp", 786)
    stem = it["doc"].stem if it["doc"] else ""
    it["other_images"] = []
    for o in it.get("others", []):
        src = it["session"] / "renders" / f"{stem}-{o}.png"
        if src.exists():
            it["other_images"].append((o, webp(src, it["dir"] / f"screen-{o}.webp", 786)))
    edit = it["dir"] / "edit"
    for name in ("before", "after", "editor"):
        p = edit / f"{name}.png"
        if p.exists():
            webp(p, edit / f"{name}.webp", 786 if name != "editor" else 1440)
    if (edit / "edit.json").exists():
        it["edit"] = json.loads((edit / "edit.json").read_text())
        a = Image.open(edit / "before.png").convert("RGB")
        b = Image.open(edit / "after.png").convert("RGB")
        if a.size == b.size:
            r, g, bl = ImageChops.difference(a, b).split()
            m = ImageChops.lighter(ImageChops.lighter(r, g), bl).point(lambda v: 255 if v > 25 else 0)
            it["edit"]["pixels_changed"] = round(100 * m.histogram()[255] / (a.size[0] * a.size[1]), 2)


def checks(binary, it):
    if not it["doc"]:
        return
    r = sh([str(binary), "check", str(it["doc"]), "--json"])
    try:
        v = json.loads(r.stdout)
    except json.JSONDecodeError:
        return
    for sc in v if isinstance(v, list) else [v]:
        if sc.get("screen") != it["frame"]:
            continue
        it["check"] = {"errors": sc["errors"], "warnings": sc["warnings"]}
        lines = [f"{d.get('severity', '')} {d.get('check', '')} {d.get('path', '')}: {d.get('message', '')}" for d in sc.get("defects", [])]
        f = it["dir"] / "check.txt"
        if lines:
            f.write_text(f"underpaint check on the document as the agent left it, screen {it['frame']}\n\n" + "\n".join(lines) + "\n")
            it["check_file"] = f
        elif f.exists():
            f.unlink()


def exports(gallery, data, pixeldiff):
    rows = json.loads((pixeldiff / "pixeldiff.json").read_text())["rows"]
    for p in data:
        for it in p["items"]:
            case = f"{p['key']}-{it['frame']}"
            work = pixeldiff / "work" / case
            if not work.exists():
                continue
            out = it["dir"] / "export"
            if out.exists():
                shutil.rmtree(out)
            out.mkdir(parents=True)
            h = work / "html"
            hsrc = h if (h / "index.html").exists() else next((d for d in h.iterdir() if (d / "index.html").exists()), None)
            if hsrc:
                shutil.copytree(hsrc, out / "html")
            dist = work / "react" / "dist"
            if dist.exists():
                shutil.copytree(dist, out / "react")
            diff = {}
            for r in rows:
                if r.get("case") == case and r.get("scale") == 1 and "differ" in r:
                    diff[r["target"]] = round(r["differ"], 2)
                    if r.get("errors"):
                        diff[f"{r['target']}_errors"] = r["errors"]
            (out / "diff.json").write_text(json.dumps(diff, indent=2))
            for t in ("html", "react"):
                sbs = pixeldiff / f"{case}@1x-{t}-sbs.png"
                if sbs.exists():
                    webp(sbs, out / f"{t}-sbs.webp")


def editor_copy(gallery, dist):
    dst = gallery / "editor"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(dist, dst, ignore=shutil.ignore_patterns("demo"))
    demo = dst / "demo"
    demo.mkdir()
    listing = []
    for key, title, _, _ in PRODUCTS:
        doc = gallery / "docs" / f"{key}.up"
        if doc.exists():
            shutil.copy2(doc, demo / f"{key}.up")
            listing.append({"name": key, "title": title, "path": f"demo/{key}.up"})
    (demo / "index.json").write_text(json.dumps(listing, indent=2))


def rel(path, base):
    return str(Path(path).resolve().relative_to(base.resolve()))


def fmt_s(s):
    if s is None:
        return "?"
    s = float(s)
    return f"{s:.0f} s" if s < 90 else f"{s / 60:.1f} min"


def edit_line(e):
    if not e:
        return ""
    kind = {"text": "text change", "color": "colour change", "reorder": "drag to reorder"}.get(e["type"], e["type"])
    what = e["path"].split("/", 1)[-1]
    if e["type"] == "text":
        detail = f"to “{e['value']}”"
    elif e["type"] == "color":
        detail = f"to {e['value']}"
    else:
        detail = f"after {e['after'].split('/')[-1]}"
    px = f", {e['pixels_changed']:.2f}% of pixels changed" if "pixels_changed" in e else ""
    return f"{kind} on {what} {detail}{px}"


def page(gallery, data, notes):
    esc = html.escape
    cards = []
    for p in data:
        rows = []
        for it in p["items"]:
            img = rel(it["image"], gallery) if it.get("image") else ""
            sess = rel(it["session"], gallery)
            d = it["dir"]
            links = [f'<a href="editor/index.html?doc={esc(p["key"])}">open in editor</a>', f'<a href="{esc(sess)}/transcript.md">transcript</a>']
            for o, im in it.get("other_images", []):
                links.append(f'<a href="{esc(rel(im, gallery))}">{esc(o)} frame</a>')
            if (d / "export" / "react" / "index.html").exists():
                links.append(f'<a href="{esc(rel(d / "export" / "react" / "index.html", gallery))}">run the code (React)</a>')
            if (d / "export" / "html" / "index.html").exists():
                links.append(f'<a href="{esc(rel(d / "export" / "html" / "index.html", gallery))}">HTML</a>')
            facts = []
            e = it.get("edit")
            if e and (d / "edit" / "after.webp").exists():
                facts.append(f'Hand edit in the editor: {esc(edit_line(e))} (<a href="{esc(rel(d / "edit" / "before.webp", gallery))}">before</a>, <a href="{esc(rel(d / "edit" / "after.webp", gallery))}">after</a>, <a href="{esc(rel(d / "edit" / "editor.webp", gallery))}">editor</a>)')
            diff = d / "export" / "diff.json"
            if diff.exists():
                dd = json.loads(diff.read_text())
                parts = [f"{t} {dd[t]:.1f}%" for t in ("react", "html") if t in dd]
                if parts:
                    facts.append("Export vs canvas, pixels that differ: " + ", ".join(parts))
            ck = it.get("check")
            if ck:
                txt = f"Checker on the agent's document: {ck['errors']} errors, {ck['warnings']} warnings"
                if it.get("check_file"):
                    txt += f' (<a href="{esc(rel(it["check_file"], gallery))}">list</a>)'
                facts.append(txt)
            note = notes.get(f"{p['key']}/{it['key']}")
            if note:
                facts.append(esc(note))
            tools = ", ".join(f"{k.split('__')[-1]} {v}" for k, v in sorted(it["tool_counts"].items(), key=lambda kv: -kv[1]))
            rows.append(f"""
      <figure class="shot">
        <a class="pic" href="{esc(img)}"><img src="{esc(img)}" alt="{esc(p['title'])}: {esc(it['frame'] or it['key'])}, the agent's render" loading="lazy"><span class="tag">agent's render</span></a>
        <figcaption>
          <p class="prompt">{'<span class="cont">same chat</span> ' if it['follow_up'] else ''}“{esc(it['prompt'])}”</p>
          <p class="nums">{fmt_s(it['wall_s'])} · {it['turns']} turns · {it['tool_calls']} tool calls · {it['attempts']} attempt{'s' if it['attempts'] != 1 else ''}{f" · ${it['cost']:.2f}" if it['cost'] else ''}</p>
          <p class="tools">{esc(tools)}</p>
          {''.join(f'<p class="fact">{f}</p>' for f in facts)}
          <p class="links">{' · '.join(links)}</p>
        </figcaption>
      </figure>""")
        cards.append(f"""
  <section class="product">
    <header><h2>{esc(p['title'])}</h2><span>{esc(p['kind'])}</span></header>
    <div class="row">{''.join(rows)}
    </div>
  </section>""")
    model = next((it["model"] for p in data for it in p["items"] if it.get("model")), "opus")
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Underpaint: Figma for AI agents, open source</title>
<meta name="description" content="Underpaint is Figma for AI agents: Claude Code designs app screens, you edit them in a Figma-style editor, and they export to React. One 21 MB binary.">
<link rel="canonical" href="https://apps-for-ai-agents.github.io/underpaint/">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Underpaint">
<meta property="og:title" content="Underpaint: Figma for AI agents">
<meta property="og:description" content="Your agent designs app screens, you edit them like in Figma, they export to React. One 21 MB binary.">
<meta property="og:url" content="https://apps-for-ai-agents.github.io/underpaint/">
<meta property="og:image" content="https://apps-for-ai-agents.github.io/underpaint/social-preview.png">
<meta property="og:image:width" content="1280">
<meta property="og:image:height" content="640">
<meta property="og:image:alt" content="The Underpaint editor with a music player screen an AI agent designed, next to the same screen running as an exported React app">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="Underpaint: Figma for AI agents">
<meta name="twitter:description" content="Your agent designs app screens, you edit them like in Figma, they export to React. One 21 MB binary.">
<meta name="twitter:image" content="https://apps-for-ai-agents.github.io/underpaint/social-preview.png">
<meta name="twitter:image:alt" content="The Underpaint editor with a music player screen an AI agent designed, next to the same screen running as an exported React app">
<script type="application/ld+json">{{"@context":"https://schema.org","@type":"SoftwareApplication","name":"Underpaint","description":"Underpaint is Figma for AI agents: a coding agent designs app and web screens as text, you edit them in a Figma-style editor, and they export to React and HTML. One 21 MB binary with an MCP server and CLI.","applicationCategory":"DesignApplication","operatingSystem":"macOS, Linux, Windows","softwareVersion":"0.1.0","fileSize":"21 MB","downloadUrl":"https://github.com/apps-for-ai-agents/underpaint/releases/latest","offers":{{"@type":"Offer","price":"0","priceCurrency":"USD"}},"isAccessibleForFree":true,"license":"https://github.com/apps-for-ai-agents/underpaint/blob/main/LICENSE","codeRepository":"https://github.com/apps-for-ai-agents/underpaint","sameAs":["https://github.com/apps-for-ai-agents/underpaint"],"url":"https://apps-for-ai-agents.github.io/underpaint/","image":"https://apps-for-ai-agents.github.io/underpaint/social-preview.png","screenshot":["https://apps-for-ai-agents.github.io/underpaint/kestrel/home/screen.webp","https://apps-for-ai-agents.github.io/underpaint/tally/overview/screen.webp"],"author":{{"@type":"Person","name":"mikamika06","url":"https://github.com/mikamika06"}}}}</script>
<style>
:root{{--ink:#16161A;--muted:#6B6B73;--line:#E4E4E8;--bg:#F4F4F6}}
*{{box-sizing:border-box}}
body{{margin:0;background:var(--bg);color:var(--ink);font:15px/1.5 Inter,ui-sans-serif,system-ui,-apple-system,sans-serif}}
main{{max-width:1440px;margin:0 auto;padding:48px 32px 96px}}
h1{{font-size:40px;letter-spacing:-1px;margin:0 0 8px}}
.lede{{color:var(--muted);max-width:760px;margin:0 0 40px}}
.product{{margin:0 0 56px}}
.product header{{display:flex;align-items:baseline;gap:12px;margin:0 0 16px}}
.product h2{{font-size:24px;margin:0;letter-spacing:-.4px}}
.product header span{{color:var(--muted)}}
.row{{display:grid;grid-template-columns:repeat(auto-fill,minmax(320px,1fr));gap:24px}}
.shot{{margin:0;background:#fff;border:1px solid var(--line);border-radius:16px;overflow:hidden;display:flex;flex-direction:column}}
.pic{{display:block;position:relative;background:#E9E9EC}}
.tag{{position:absolute;left:12px;top:12px;font-size:11px;color:var(--muted);background:#fff;border:1px solid var(--line);border-radius:999px;padding:2px 8px}}
.shot img{{display:block;width:100%;height:520px;object-fit:contain}}
figcaption{{padding:14px 16px 16px;font-size:13px}}
figcaption p{{margin:0 0 6px}}
.prompt{{font-size:14px}}
.cont{{font-size:11px;color:var(--muted);border:1px solid var(--line);border-radius:999px;padding:1px 7px;margin-right:2px}}
.nums{{font-variant-numeric:tabular-nums}}
.tools,.fact{{color:var(--muted)}}
a{{color:#3A3AD9;text-decoration:none}}
a:hover{{text-decoration:underline}}
.intro{{font-size:17px;max-width:760px;margin:0 0 16px}}
footer{{color:var(--muted);font-size:13px;border-top:1px solid var(--line);padding-top:24px;max-width:760px}}
footer p{{margin:0 0 8px}}
</style>
</head>
<body>
<main>
  <h1>Underpaint: Figma for AI agents</h1>
  <p class="intro">An open-source Figma alternative made for coding agents: your agent designs app and web screens through Underpaint's MCP server, you open and edit them in a Figma-style editor, and they export to React and HTML that run. One 21 MB binary for macOS, Linux and Windows. <a href="https://github.com/apps-for-ai-agents/underpaint">Source and install on GitHub</a> · <a href="https://github.com/apps-for-ai-agents/underpaint/releases/latest">Download</a> · <a href="editor/index.html?doc=kestrel">Open a design in the editor</a></p>
  <p class="lede">Every screen here was designed by Claude Code ({esc(model)}) in a real headless session that had only the Underpaint MCP tools and the prompt shown; the second and third screen of each product are follow-up prompts in the same chat and the same document. Times, turns and tool calls come from each session's transcript, and attempts counts every run of that prompt. Each screen then got one edit by hand in the editor, and was exported to React and HTML and compared with the canvas pixel by pixel.</p>{''.join(cards)}
  <footer>
    <p>Underpaint 0.1.0, MIT licence: <a href="https://github.com/apps-for-ai-agents/underpaint">github.com/apps-for-ai-agents/underpaint</a></p>
    <p>Underpaint is not affiliated with, endorsed by or connected to Figma, Inc. "Figma" is a trademark of Figma, Inc., used here only to describe what kind of tool this is.</p>
  </footer>
</main>
</body>
</html>
"""


def main():
    ap = argparse.ArgumentParser(description="Collect the gallery sessions and write gallery/index.html")
    ap.add_argument("--bin", default=str(REPO / "target" / "release" / "underpaint"))
    ap.add_argument("--gallery", default=str(REPO / "gallery"))
    ap.add_argument("--pixeldiff", help="output folder of oracle/pixeldiff.mjs run on gallery/docs/*.up")
    ap.add_argument("--editor-dist", default=str(REPO / "editor" / "dist"))
    a = ap.parse_args()
    gallery = Path(a.gallery).resolve()
    data = collect(Path(a.bin), gallery)
    for p in data:
        for it in p["items"]:
            images(it)
            checks(Path(a.bin), it)
    if a.pixeldiff:
        exports(gallery, data, Path(a.pixeldiff))
    for p in data:
        doc = gallery / "docs" / f"{p['key']}.up"
        last = p["items"][-1]["doc"]
        if last and not doc.exists():
            doc.parent.mkdir(exist_ok=True)
            shutil.copy2(last, doc)
    if Path(a.editor_dist).joinpath("index.html").exists():
        editor_copy(gallery, Path(a.editor_dist))
    notes_file = gallery / "notes.json"
    notes = json.loads(notes_file.read_text()) if notes_file.exists() else {}
    (gallery / "index.html").write_text(page(gallery, data, notes))
    summary = []
    for p in data:
        for it in p["items"]:
            diff = it["dir"] / "export" / "diff.json"
            summary.append({"product": p["key"], "screen": it["key"], "frame": it["frame"], "wall_s": it["wall_s"], "turns": it["turns"], "tool_calls": it["tool_calls"], "tool_errors": it["tool_errors"], "attempts": it["attempts"], "cost_usd": round(it["cost"], 2) if it["cost"] else None, "check": it.get("check"), "edit": edit_line(it.get("edit")), "export_diff": json.loads(diff.read_text()) if diff.exists() else None})
    (gallery / "summary.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False))
    print(json.dumps(summary, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main()
