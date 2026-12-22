import json, os, re, sys

lucide = sys.argv[1]
octicons = sys.argv[2]
out = sys.argv[3]
names = """mouse-pointer-2 hand frame square circle minus slash type pen-tool image rows-3 columns-3 layers layers-2
layout-grid square-dashed hexagon star spline smile chart-column component diamond square-dashed-bottom
separator-horizontal move-horizontal move-vertical smartphone eye eye-off lock lock-open chevron-right chevron-down
chevron-up chevron-left chevrons-up-down plus search x check ellipsis settings-2 sliders-horizontal copy clipboard
download upload external-link play sun moon monitor code file file-text files folder triangle-alert circle-alert
octagon-alert circle-x info wand-sparkles crosshair scan zoom-in zoom-out maximize undo-2 redo-2 share share-2
command keyboard palette pipette grip-vertical link unlink blend droplet align-left align-center align-right
align-justify baseline arrow-right arrow-down arrow-up arrow-left wrap-text move rotate-cw rotate-ccw
square-round-corner a-large-small letter-text circle-check locate-fixed panel-left panel-right panel-bottom
sparkles shapes swatch-book layout-template trash-2 grid-3x3 scaling maximize-2 minimize-2 arrow-left-right
arrow-up-down align-start-vertical align-center-vertical align-end-vertical align-start-horizontal
align-center-horizontal align-end-horizontal align-horizontal-distribute-center align-vertical-distribute-center
square-mouse-pointer text-cursor whole-word ruler box group ungroup square-dot circle-dashed sun-medium contrast
paint-bucket brush pencil app-window history book-open bring-to-front send-to-back flip-horizontal flip-vertical
list-tree list-filter arrow-up-right square-arrow-out-up-right file-code file-image image-down package folder-open
settings refresh-cw loader-circle circle-help dot circle-dot grip grip-horizontal menu file-plus scissors
corner-down-left italic underline strikethrough case-upper case-lower case-sensitive list-ordered variable braces
hash percent space between-horizontal-start between-vertical-start stretch-horizontal stretch-vertical
fold-horizontal fold-vertical unfold-horizontal unfold-vertical text-align-start square-split-horizontal
arrow-down-to-line arrow-up-to-line panel-top columns-2 rows-2 maximize-2 radius corner-up-left
""".split()
seen = []
icons = {}
for n in names:
    if n in icons:
        continue
    p = os.path.join(lucide, n + ".svg")
    if not os.path.exists(p):
        print("missing", n, file=sys.stderr)
        continue
    s = open(p).read()
    s = re.sub(r"<!--.*?-->", "", s, flags=re.S)
    body = re.search(r"<svg[^>]*>(.*)</svg>", s, re.S).group(1)
    body = re.sub(r"\s+", " ", body).strip().replace("> <", "><")
    icons[n] = body
gh = open(os.path.join(octicons, "mark-github-24.svg")).read()
icons["github"] = "F" + re.search(r'<path d="([^"]+)"', gh).group(1)
with open(out, "w") as f:
    f.write("export const ICONS: Record<string, string> = {\n")
    for k in icons:
        f.write("  " + json.dumps(k) + ": " + json.dumps(icons[k]) + ",\n")
    f.write("};\n\nexport type IconName = keyof typeof ICONS;\n")
print(len(icons), "icons")
