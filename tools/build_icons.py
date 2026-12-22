import sys, os, re
import xml.etree.ElementTree as ET

src = sys.argv[1]
out = sys.argv[2]
names = """search x check plus minus menu chevron-down chevron-up chevron-left chevron-right chevrons-up-down
arrow-left arrow-right arrow-up arrow-down arrow-up-right arrow-up-down house user users user-plus circle-user settings
bell bell-off mail lock lock-open eye eye-off heart star share share-2 trash-2 pencil square-pen calendar clock
map-pin phone camera image file file-text folder download upload filter ellipsis ellipsis-vertical log-in log-out
credit-card shopping-cart shopping-bag tag gift bookmark message-circle message-square send paperclip link
external-link globe info circle-help circle-alert triangle-alert circle-check circle-x circle-plus circle square
refresh-cw rotate-ccw play pause skip-forward skip-back volume-2 volume-x mic video wifi battery bluetooth sun moon
cloud zap activity chart-column chart-pie chart-line trending-up trending-down dollar-sign euro percent wallet
briefcase building layout-grid layout-dashboard list grid-3x3 sliders-horizontal toggle-left toggle-right copy
clipboard save printer inbox archive flag award shield shield-check key fingerprint smartphone laptop monitor
package truck map navigation compass car plane coffee music book book-open graduation-cap sparkles rocket
lightbulb thumbs-up thumbs-down smile at-sign hash scan qr-code headphones receipt history list-checks
circle-dot badge-check crown flame leaf umbrella utensils dumbbell bike bus train-front hotel bed ticket
calendar-days clock-3 timer alarm-clock mail-open message-circle-more phone-call user-round users-round
sliders-vertical funnel arrow-down-up plus-square minus-circle loader-circle panel-left mouse-pointer-click
wand-sparkles palette type bold italic underline align-left align-center align-right code terminal database
server cpu hard-drive trash list-filter circle-question-mark circle-exclamation-point triangle-exclamation-point
fingerprint-pattern list-music circle-minus square-plus circle-arrow-right triangle""".split()
aliases = {
 "home": "house", "edit": "pencil", "more-horizontal": "ellipsis", "more-vertical": "ellipsis-vertical",
  "check-circle": "circle-check", "x-circle": "circle-x", "plus-circle": "circle-plus", "bar-chart": "chart-column",
 "pie-chart": "chart-pie", "line-chart": "chart-line", "sliders": "sliders-horizontal", "grid": "grid-3x3",
 "unlock": "lock-open", "user-circle": "circle-user", "close": "x", "trash": "trash-2", "cart": "shopping-cart",
 "settings-2": "sliders-horizontal", "trash-2": "trash", "filter": "list-filter", "circle-help": "circle-question-mark",
 "alert-circle": "circle-exclamation-point", "circle-alert": "circle-exclamation-point", "alert-triangle": "triangle-exclamation-point",
 "triangle-alert": "triangle-exclamation-point", "help-circle": "circle-question-mark", "fingerprint": "fingerprint-pattern",
 "music": "list-music", "minus-circle": "circle-minus", "plus-square": "square-plus", "loader": "loader-circle", "spinner": "loader-circle", "dashboard": "layout-dashboard",
}
def num(s):
    return s.strip()
lines = []
seen = set()
missing = []
for n in names:
    p = os.path.join(src, n + ".svg")
    if not os.path.exists(p):
        missing.append(n); continue
    if n in seen: continue
    seen.add(n)
    root = ET.parse(p).getroot()
    parts = []
    for el in root:
        tag = el.tag.split('}')[-1]
        a = el.attrib
        if tag == "path": parts.append("P " + a["d"])
        elif tag == "circle": parts.append("C %s %s %s" % (a["cx"], a["cy"], a["r"]))
        elif tag == "ellipse": parts.append("E %s %s %s %s" % (a["cx"], a["cy"], a["rx"], a["ry"]))
        elif tag == "rect": parts.append("R %s %s %s %s %s %s" % (a.get("x","0"), a.get("y","0"), a["width"], a["height"], a.get("rx","0"), a.get("ry", a.get("rx","0"))))
        elif tag == "line": parts.append("L %s %s %s %s" % (a["x1"], a["y1"], a["x2"], a["y2"]))
        elif tag == "polyline": parts.append("Y " + " ".join(a["points"].replace(",", " ").split()))
        elif tag == "polygon": parts.append("G " + " ".join(a["points"].replace(",", " ").split()))
        else: raise SystemExit("unknown tag %s in %s" % (tag, n))
    lines.append(n + "\t" + ";".join(parts))
for k, v in aliases.items():
    if v in seen: lines.append("=" + k + "\t" + v)
open(out, "w").write("\n".join(lines) + "\n")
print(len(seen), "icons;", "missing:", missing)
