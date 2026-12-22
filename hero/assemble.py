import argparse
import json
import shutil
import subprocess
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont, ImageStat

HERE = Path(__file__).resolve().parent
FONT = HERE.parent / "editor" / "dist" / "fonts" / "InterVariable.ttf"
NICE = [2, 3, 4, 6, 8, 10, 12, 16, 20, 24, 30, 40]


def badge(path, text):
    im = Image.open(path).convert("RGB")
    d = ImageDraw.Draw(im)
    f = ImageFont.truetype(str(FONT), 40)
    try:
        f.set_variation_by_name("Bold")
    except (OSError, ValueError):
        pass
    w = d.textlength(text, font=f)
    x1, y0 = 1256, 24
    x0 = x1 - 132
    d.rounded_rectangle([x0, y0, x1, y0 + 56], radius=28, fill=(156, 200, 255))
    d.text((x0 + (132 - w) / 2, y0 + 6), text, font=f, fill=(17, 18, 20))
    out = Path(path).with_name(Path(path).stem + "-b.jpg")
    im.save(out, quality=92)
    return str(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("frames")
    ap.add_argument("--out", default=str(HERE))
    ap.add_argument("--build-s", type=float, default=3.4)
    ap.add_argument("--wait-s", type=float, default=1.4)
    ap.add_argument("--keep", action="store_true")
    ap.add_argument("--type-scale", type=float, default=0.55)
    a = ap.parse_args()
    fr = Path(a.frames)
    meta = json.loads((fr / "frames.json").read_text())
    shots = meta["shots"]
    build = [s for s in shots if s["phase"] == "build"]
    real = (build[-1]["t"] - build[0]["t"]) / 1000 if len(build) > 1 else 1
    split = next((i for i, s in enumerate(build) if ImageStat.Stat(Image.open(s["file"]).convert("L").crop((444, 104, 1256, 696)).resize((203, 148))).stddev[0] > 20), 0)
    parts = [build[: split + 1], build[split:]] if split > 0 else [build]
    budgets = [a.wait_s, a.build_s] if split > 0 else [a.build_s]
    kept = []
    times = {}
    speeds = []
    for part, budget in zip(parts, budgets):
        span = (part[-1]["t"] - part[0]["t"]) / 1000 if len(part) > 1 else 0.1
        factor = next((k for k in NICE if span / k <= budget), NICE[-1])
        speeds.append({"real_s": round(span, 1), "speed": factor})
        mine = []
        for s in part[:-1] if part is not parts[-1] else part:
            if not mine or (s["t"] - mine[-1]["t"]) / 1000 >= factor / 30 or s is part[-1]:
                mine.append(s)
        nxt = part[-1]
        for i, s in enumerate(mine):
            follow = mine[i + 1] if i + 1 < len(mine) else (nxt if part is not parts[-1] else None)
            times[id(s)] = ((follow["t"] - s["t"]) / 1000 / factor) if follow else 0.4
            s["out"] = badge(s["file"], f"{factor}x")
        kept += mine
    factor = "/".join(str(x["speed"]) for x in speeds)
    seq = [s for s in shots if s["phase"] == "open"] + [s for s in shots if s["phase"] != "open" and (s["phase"] != "build" or id(s) in times)]
    lines = []
    starts = []
    total = 0.0
    for i, s in enumerate(seq):
        if s["phase"] == "build":
            dur = times[id(s)]
        elif s["phase"] == "type":
            dur = (s.get("dur") or 100) / 1000 * a.type_scale
        else:
            dur = (s.get("dur") or 100) / 1000
        dur = max(dur, 1 / 30)
        if not starts or starts[-1][0] != s["phase"]:
            starts.append((s["phase"], round(total, 2)))
        lines.append((total, s.get("out", s["file"])))
        total += dur
    tl = fr / "timeline"
    if tl.exists():
        shutil.rmtree(tl)
    tl.mkdir()
    n = round(total * 30)
    k = 0
    for i in range(n):
        t = i / 30
        while k + 1 < len(lines) and lines[k + 1][0] <= t:
            k += 1
        (tl / f"{i:06d}.jpg").symlink_to(lines[k][1])
    out = Path(a.out)
    mp4 = out / "hero.mp4"
    gif = out / "hero.gif"
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", "30", "-i", str(tl / "%06d.jpg"), "-vf", "format=yuv420p", "-c:v", "libx264", "-preset", "slow", "-crf", "23", "-movflags", "+faststart", str(mp4)], check=True)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(mp4), "-vf", "fps=12,scale=830:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=160:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle", str(gif)], check=True)
    probe = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-count_frames", "-show_entries", "stream=width,height,nb_read_frames:format=duration,size", "-of", "json", str(mp4)], capture_output=True, text=True).stdout
    gprobe = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-count_frames", "-show_entries", "stream=width,height,nb_read_frames:format=duration,size", "-of", "json", str(gif)], capture_output=True, text=True).stdout
    report = {"session_s": round(meta["sessionMs"] / 1000, 1), "build_real_s": round(real, 1), "speed": factor, "segments": speeds, "planned_s": round(total, 2), "phase_starts": starts, "frames_in": len(seq), "build_frames": len(kept), "build_s": round(sum(times.values()), 2), "mp4": json.loads(probe), "gif": json.loads(gprobe), "exported_via": meta.get("exportedVia"), "drag": meta.get("pick"), "edit_saved": meta.get("edit", {}).get("changed")}
    (out / "hero.json").write_text(json.dumps(report, indent=2))
    print(json.dumps(report, indent=1))
    if not a.keep:
        shutil.rmtree(fr)


if __name__ == "__main__":
    main()
