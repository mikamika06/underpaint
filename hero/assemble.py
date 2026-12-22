import argparse
import json
import shutil
import subprocess
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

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
    x1, y1 = 1256, 24
    x0, y0 = x1 - w - 36, y1
    d.rounded_rectangle([x0, y0, x1, y0 + 56], radius=28, fill=(156, 200, 255))
    d.text((x0 + 18, y0 + 6), text, font=f, fill=(17, 18, 20))
    im.save(path, quality=92)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("frames")
    ap.add_argument("--out", default=str(HERE))
    ap.add_argument("--build-s", type=float, default=5.0)
    ap.add_argument("--keep", action="store_true")
    a = ap.parse_args()
    fr = Path(a.frames)
    meta = json.loads((fr / "frames.json").read_text())
    shots = meta["shots"]
    build = [s for s in shots if s["phase"] == "build"]
    real = (build[-1]["t"] - build[0]["t"]) / 1000 if len(build) > 1 else 1
    need = real / a.build_s
    factor = next((k for k in NICE if k >= need), NICE[-1])
    seq = [s for s in shots if s["phase"] == "open"] + [s for s in shots if s["phase"] != "open"]
    lines = []
    total = 0.0
    for i, s in enumerate(seq):
        if s["phase"] == "build":
            j = shots.index(s)
            nxt = shots[j + 1] if j + 1 < len(shots) and shots[j + 1]["phase"] == "build" else None
            dur = ((nxt["t"] - s["t"]) / 1000 / factor) if nxt else 0.4
            badge(s["file"], f"{factor}x")
        else:
            dur = (s.get("dur") or 100) / 1000
        dur = max(dur, 1 / 30)
        total += dur
        lines.append(f"file '{s['file']}'\nduration {dur:.4f}")
    lines.append(f"file '{seq[-1]['file']}'")
    lst = fr / "list.txt"
    lst.write_text("\n".join(lines) + "\n")
    out = Path(a.out)
    mp4 = out / "hero.mp4"
    gif = out / "hero.gif"
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", str(lst), "-vf", "fps=30,format=yuv420p", "-c:v", "libx264", "-preset", "slow", "-crf", "23", "-movflags", "+faststart", str(mp4)], check=True)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(mp4), "-vf", "fps=12,scale=830:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=160:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle", str(gif)], check=True)
    probe = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-count_frames", "-show_entries", "stream=width,height,nb_read_frames:format=duration,size", "-of", "json", str(mp4)], capture_output=True, text=True).stdout
    gprobe = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-count_frames", "-show_entries", "stream=width,height,nb_read_frames:format=duration,size", "-of", "json", str(gif)], capture_output=True, text=True).stdout
    report = {"session_s": round(meta["sessionMs"] / 1000, 1), "build_real_s": round(real, 1), "speed": factor, "planned_s": round(total, 2), "frames_in": len(seq), "mp4": json.loads(probe), "gif": json.loads(gprobe), "exported_via": meta.get("exportedVia"), "drag": meta.get("pick"), "edit_saved": meta.get("edit", {}).get("changed")}
    (out / "hero.json").write_text(json.dumps(report, indent=2))
    print(json.dumps(report, indent=1))
    if not a.keep:
        shutil.rmtree(fr)


if __name__ == "__main__":
    main()
