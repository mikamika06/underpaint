import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXE = "underpaint.exe" if os.name == "nt" else "underpaint"
BIN = os.environ.get("UNDERPAINT", os.path.join(ROOT, "target", "release", EXE))
if not os.path.exists(BIN):
    BIN = os.path.join(ROOT, "target", "debug", EXE)

EXPECT = re.compile(r"//\s*expect:\s*([a-z-]+)\s+(\S+)")


def expectations(path):
    out = []
    with open(path) as f:
        for line in f:
            m = EXPECT.search(line)
            if m:
                out.append((m.group(1), m.group(2).strip("/")))
    return out


def names_node(path, want):
    segs = path.split("/")
    k = 0
    for w in want.split("/"):
        while k < len(segs) and segs[k] != w:
            k += 1
        if k == len(segs):
            return False
        k += 1
    return True


def matches(defect, check, want):
    same = defect["check"] == check
    if check == "outside" and defect["check"] == "overflow" and "past the" in defect["message"]:
        same = True
    if not same:
        return False
    paths = [defect["path"]]
    if defect.get("other") and defect["check"] in ("overlap", "spacing"):
        paths.append(defect["other"])
    return any(names_node(p, want) for p in paths)


def run(path):
    r = subprocess.run([BIN, "check", path, "--json"], capture_output=True, text=True)
    data = json.loads(r.stdout)
    if isinstance(data, list):
        defects = [d for rep in data for d in rep["defects"]]
    else:
        defects = data.get("defects", [])
    return defects


def main():
    folder = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "tests/corpus-tuning")
    files = sorted(f for f in os.listdir(folder) if f.endswith(".up"))
    rows = []
    tot = {"expected": 0, "tp": 0, "fn": 0, "fp_err": 0, "fp_warn": 0}
    misses = []
    extras = []
    for f in files:
        p = os.path.join(folder, f)
        exp = expectations(p)
        defects = run(p)
        used = set()
        merged = set()
        tp = 0
        for check, suffix in exp:
            hit = None
            for i, d in enumerate(defects):
                if i in used and not (check == "outside" and d["check"] == "overflow" and i not in merged):
                    continue
                if matches(d, check, suffix):
                    hit = i
                    break
            if hit is None:
                misses.append(f"{f}: {check} {suffix}")
            else:
                if hit in used:
                    merged.add(hit)
                used.add(hit)
                tp += 1
        fp = [d for i, d in enumerate(defects) if i not in used]
        fpe = sum(1 for d in fp if d["severity"] == "error")
        fpw = len(fp) - fpe
        for d in fp:
            extras.append(f"{f}: {d['severity']} {d['check']} {d['path']} :: {d['message']}")
        rows.append((f, len(exp), tp, len(exp) - tp, fpe, fpw))
        tot["expected"] += len(exp)
        tot["tp"] += tp
        tot["fn"] += len(exp) - tp
        tot["fp_err"] += fpe
        tot["fp_warn"] += fpw
    print(f"{'screen':<28} {'planted':>7} {'caught':>6} {'missed':>6} {'extra E':>7} {'extra W':>7}")
    for r in rows:
        print(f"{r[0]:<28} {r[1]:>7} {r[2]:>6} {r[3]:>6} {r[4]:>7} {r[5]:>7}")
    print(f"{'TOTAL':<28} {tot['expected']:>7} {tot['tp']:>6} {tot['fn']:>6} {tot['fp_err']:>7} {tot['fp_warn']:>7}")
    if misses:
        print("\nmissed:")
        for m in misses:
            print("  " + m)
    if extras:
        print("\nnot planted (false alarms or unplanned real defects):")
        for e in extras:
            print("  " + e)
    found = tot["tp"] + tot["fp_err"] + tot["fp_warn"]
    summary = {
        "screens": len(files),
        "planted": tot["expected"],
        "caught": tot["tp"],
        "recall": round(tot["tp"] / tot["expected"], 3) if tot["expected"] else None,
        "extra_errors": tot["fp_err"],
        "extra_warnings": tot["fp_warn"],
        "precision": round(tot["tp"] / found, 3) if found else None,
    }
    print("\n" + json.dumps(summary))


if __name__ == "__main__":
    main()
