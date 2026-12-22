import json
import os
import re
import sys
import zlib
import xml.etree.ElementTree as ET

LEGACY_ALIASES = {
    "home": "house", "edit": "pencil", "more-horizontal": "ellipsis", "more-vertical": "ellipsis-vertical",
    "check-circle": "circle-check", "x-circle": "circle-x", "plus-circle": "circle-plus", "bar-chart": "chart-column",
    "pie-chart": "chart-pie", "line-chart": "chart-line", "sliders": "sliders-horizontal", "grid": "grid-3x3",
    "unlock": "lock-open", "user-circle": "circle-user", "close": "x", "cart": "shopping-cart",
    "settings-2": "sliders-horizontal", "filter": "list-filter", "circle-help": "circle-question-mark",
    "alert-circle": "circle-alert", "alert-triangle": "triangle-alert", "help-circle": "circle-question-mark",
    "minus-circle": "circle-minus", "plus-square": "square-plus", "loader": "loader-circle", "spinner": "loader-circle",
    "dashboard": "layout-dashboard", "circle-exclamation-point": "circle-alert",
    "triangle-exclamation-point": "triangle-alert", "fingerprint-pattern": "fingerprint",
}

PH_WEIGHTS = ["regular", "thin", "light", "bold", "fill", "duotone"]

TOKEN = re.compile(r"[MmZzLlHhVvCcSsQqTtAa]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")
ARGS = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "T": 2, "A": 7, "Z": 0}


def tokenize(d):
    out = []
    i = 0
    while i < len(d):
        c = d[i]
        if c in " ,\t\n\r":
            i += 1
            continue
        m = TOKEN.match(d, i)
        if not m:
            raise ValueError("bad path near %r" % d[i:i + 20])
        out.append(m.group(0))
        i = m.end()
    return out


def split_flags(tokens):
    res = []
    cmd = None
    argi = 0
    for t in tokens:
        if t[0].isalpha():
            cmd = t
            argi = 0
            res.append(t)
            continue
        if cmd in "Aa":
            k = argi % 7
            if k in (3, 4) and len(t) > 1 and t[0] in "01" and not t.startswith(("0.", "1.")):
                res.append(t[0])
                argi += 1
                rest = t[1:]
                if k == 3 and rest and rest[0] in "01" and (len(rest) == 1 or not rest.startswith(("0.", "1."))):
                    res.append(rest[0])
                    argi += 1
                    rest = rest[1:]
                if rest:
                    res.append(rest)
                    argi += 1
                continue
        res.append(t)
        argi += 1
    return res


def parse_path(d):
    toks = split_flags(tokenize(d))
    segs = []
    i = 0
    cmd = None
    cx = cy = 0.0
    sx = sy = 0.0
    while i < len(toks):
        t = toks[i]
        if t[0].isalpha():
            cmd = t
            i += 1
            if cmd in "Zz":
                segs.append(("Z", []))
                cx, cy = sx, sy
                continue
        elif cmd is None:
            raise ValueError("path starts with a number")
        up = cmd.upper()
        n = ARGS[up]
        vals = [float(v) for v in toks[i:i + n]]
        if len(vals) < n:
            raise ValueError("short path segment %s in %r" % (cmd, d[:40]))
        i += n
        rel = cmd.islower()
        if up == "H":
            x = vals[0] + (cx if rel else 0)
            segs.append(("L", [x, cy]))
            cx = x
        elif up == "V":
            y = vals[0] + (cy if rel else 0)
            segs.append(("L", [cx, y]))
            cy = y
        elif up == "A":
            x = vals[5] + (cx if rel else 0)
            y = vals[6] + (cy if rel else 0)
            segs.append(("A", vals[:5] + [x, y]))
            cx, cy = x, y
        else:
            pts = []
            for k in range(0, n, 2):
                pts += [vals[k] + (cx if rel else 0), vals[k + 1] + (cy if rel else 0)]
            segs.append((up, pts))
            cx, cy = pts[-2], pts[-1]
            if up == "M":
                sx, sy = cx, cy
                cmd = "l" if rel else "L"
    return segs


def fmt(v, q):
    s = ("%d" % v) if q == 1 else None
    if s is None:
        neg = v < 0
        a = abs(v)
        ip, fp = divmod(a, q)
        digits = len(str(q)) - 1
        frac = ("%0*d" % (digits, fp)).rstrip("0")
        s = str(ip) if not frac else ("%s.%s" % ("" if ip == 0 else ip, frac))
        if neg:
            s = "-" + s
    return s


def join_nums(nums):
    out = ""
    for s in nums:
        if not out or out[-1].isalpha():
            out += s
        elif s.startswith("-"):
            out += s
        elif s.startswith(".") and ("." in last_num(out) or "e" in last_num(out)):
            out += s
        else:
            out += " " + s
    return out


def last_num(s):
    m = re.search(r"[-+]?[\d.]+$", s)
    return m.group(0) if m else ""


def emit(segs, q):
    def Q(v):
        return int(round(v * q))
    out = []
    cx = cy = 0
    sx = sy = 0
    prev = None
    for cmd, vals in segs:
        if cmd == "Z":
            out.append("z")
            cx, cy = sx, sy
            prev = "z"
            continue
        if cmd == "A":
            rx, ry, rot, la, sw, x, y = vals
            X, Y = Q(x), Q(y)
            nums = [fmt(Q(rx), q), fmt(Q(ry), q), fmt(Q(rot), q), str(int(la)), str(int(sw)), fmt(X - cx, q), fmt(Y - cy, q)]
            letter = "a"
            cx, cy = X, Y
        else:
            P = [Q(v) for v in vals]
            if cmd == "L" and P[1] == cy and P[0] != cx:
                letter, nums = "h", [fmt(P[0] - cx, q)]
            elif cmd == "L" and P[0] == cx:
                letter, nums = "v", [fmt(P[1] - cy, q)]
            else:
                letter = cmd.lower()
                nums = []
                for k in range(0, len(P), 2):
                    nums += [fmt(P[k] - cx, q), fmt(P[k + 1] - cy, q)]
            cx, cy = P[-2], P[-1]
            if cmd == "M":
                sx, sy = cx, cy
        implicit = (letter == prev and letter != "m") or (prev == "m" and letter == "l")
        piece = join_nums(nums)
        if implicit:
            if piece[0] in "-.":
                if piece[0] == "." and not ("." in last_num(out[-1]) or "e" in last_num(out[-1])):
                    piece = " " + piece
            else:
                piece = " " + piece
            out[-1] += piece
        else:
            out.append(letter + piece)
        prev = "l" if letter == "m" else letter
        if letter == "m":
            prev = "m"
    return "".join(out)


def num(a, k, default="0"):
    return float(a.get(k, default))


def element_d(tag, a):
    if tag == "path":
        return a["d"]
    if tag == "circle":
        cx, cy, r = num(a, "cx"), num(a, "cy"), num(a, "r")
        return "M%s %sA%s %s 0 1 0 %s %sA%s %s 0 1 0 %s %sZ" % (cx - r, cy, r, r, cx + r, cy, r, r, cx - r, cy)
    if tag == "ellipse":
        cx, cy, rx, ry = num(a, "cx"), num(a, "cy"), num(a, "rx"), num(a, "ry")
        return "M%s %sA%s %s 0 1 0 %s %sA%s %s 0 1 0 %s %sZ" % (cx - rx, cy, rx, ry, cx + rx, cy, rx, ry, cx - rx, cy)
    if tag == "rect":
        x, y, w, h = num(a, "x"), num(a, "y"), num(a, "width"), num(a, "height")
        rx = a.get("rx")
        ry = a.get("ry", rx)
        rx = float(rx) if rx is not None else (float(ry) if ry is not None else 0.0)
        ry = float(ry) if ry is not None else rx
        rx, ry = min(rx, w / 2), min(ry, h / 2)
        if rx <= 0 or ry <= 0:
            return "M%s %sH%sV%sH%sZ" % (x, y, x + w, y + h, x)
        return ("M%s %sH%sA%s %s 0 0 1 %s %sV%sA%s %s 0 0 1 %s %sH%sA%s %s 0 0 1 %s %sV%sA%s %s 0 0 1 %s %sZ" % (
            x + rx, y, x + w - rx, rx, ry, x + w, y + ry, y + h - ry, rx, ry, x + w - rx, y + h, x + rx, rx, ry, x, y + h - ry,
            y + ry, rx, ry, x + rx, y))
    if tag == "line":
        return "M%s %sL%s %s" % (num(a, "x1"), num(a, "y1"), num(a, "x2"), num(a, "y2"))
    if tag in ("polyline", "polygon"):
        p = [float(v) for v in a["points"].replace(",", " ").split()]
        d = "M%s %s" % (p[0], p[1]) + "".join("L%s %s" % (p[k], p[k + 1]) for k in range(2, len(p) - 1, 2))
        return d + ("Z" if tag == "polygon" else "")
    raise ValueError("unknown element " + tag)


def clean_tags(name, tags, limit):
    seen = set(name.split("-"))
    out = []
    for t in tags:
        if t.startswith("$") or t.startswith("*"):
            continue
        for w in re.split(r"[\s/]+", t.lower()):
            w = re.sub(r"[^a-z0-9&-]", "", w)
            if len(w) < 2 or w in seen:
                continue
            seen.add(w)
            out.append(w)
    return out[:limit]


def build_lucide(src, tags_path, out):
    tags = json.load(open(tags_path)) if tags_path else {}
    icons_dir = os.path.join(src, "icons")
    lines = ["lucide 24 stroke"]
    names = sorted(f[:-4] for f in os.listdir(icons_dir) if f.endswith(".svg"))
    aliases = {}
    for n in names:
        root = ET.parse(os.path.join(icons_dir, n + ".svg")).getroot()
        stroke_segs = []
        parts = []
        for el in root:
            tag = el.tag.split("}")[-1]
            segs = parse_path(element_d(tag, el.attrib))
            if el.attrib.get("fill") == "currentColor":
                parts.append("*" + emit(segs, 100))
            else:
                stroke_segs += segs
        body = "|".join(([emit(stroke_segs, 100)] if stroke_segs else []) + parts)
        meta_p = os.path.join(icons_dir, n + ".json")
        own = []
        if os.path.exists(meta_p):
            meta = json.load(open(meta_p))
            own = list(meta.get("tags", [])) + [c for c in meta.get("categories", []) if not c.startswith("$")]
            for a in meta.get("aliases", []):
                an = a["name"] if isinstance(a, dict) else a
                if an not in names:
                    aliases[an] = n
        lines.append("%s\t%s\t%s" % (n, " ".join(clean_tags(n, own + tags.get(n, []), 12)), body))
    for a, b in LEGACY_ALIASES.items():
        target = b if b in names else aliases.get(b)
        if a not in names and a not in aliases and target:
            aliases[a] = target
    for a in sorted(aliases):
        lines.append("=%s\t%s" % (a, aliases[a]))
    return write(out, lines), len(names), len(aliases)


def phosphor_meta(path):
    text = open(path).read()
    meta = {}
    for m in re.finditer(r'name: "([a-z0-9-]+)",\s*pascal_name:[^\n]*\n(.*?)\n  \}', text, re.S):
        block = m.group(2)
        tm = re.search(r"tags:\s*\[(.*?)\]", block, re.S)
        tags = re.findall(r'"([^"]*)"', tm.group(1)) if tm else []
        meta[m.group(1)] = tags
    return meta


def build_phosphor(src, out):
    assets = os.path.join(src, "assets")
    meta = phosphor_meta(os.path.join(src, "dist", "index.mjs"))
    names = sorted(f[:-4] for f in os.listdir(os.path.join(assets, "regular")) if f.endswith(".svg"))
    lines = ["phosphor 256 fill"]
    for n in names:
        cols = []
        for w in PH_WEIGHTS:
            fname = n + ".svg" if w == "regular" else "%s-%s.svg" % (n, w)
            root = ET.parse(os.path.join(assets, w, fname)).getroot()
            parts = []
            for el in root:
                tag = el.tag.split("}")[-1]
                d = emit(parse_path(element_d(tag, el.attrib)), 10)
                parts.append(("~" if el.attrib.get("opacity") else "") + d)
            cols.append("|".join(parts))
        lines.append("%s\t%s\t%s" % (n, " ".join(clean_tags(n, meta.get(n, []), 12)), "\t".join(cols)))
    return write(out, lines), len(names)


def write(out, lines):
    raw = ("\n".join(lines) + "\n").encode()
    z = zlib.compress(raw, 9)
    open(out, "wb").write(z)
    return len(raw), len(z)


def main():
    if len(sys.argv) < 4:
        raise SystemExit("usage: build_icons.py LUCIDE_DIR LUCIDE_TAGS_JSON PHOSPHOR_PACKAGE_DIR [OUT_DIR]")
    out_dir = sys.argv[4] if len(sys.argv) > 4 else os.path.join(os.path.dirname(__file__), "..", "assets", "icons")
    (lr, lz), ln, la = build_lucide(sys.argv[1], sys.argv[2], os.path.join(out_dir, "lucide.z"))
    print("lucide: %d icons, %d aliases, %d bytes raw, %d bytes compressed" % (ln, la, lr, lz))
    (pr, pz), pn = build_phosphor(sys.argv[3], os.path.join(out_dir, "phosphor.z"))
    print("phosphor: %d icons x %d weights, %d bytes raw, %d bytes compressed" % (pn, len(PH_WEIGHTS), pr, pz))


if __name__ == "__main__":
    main()
