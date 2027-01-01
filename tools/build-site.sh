#!/bin/bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
if [ $# -ne 1 ]; then
  echo "usage: tools/build-site.sh OUT_DIR" >&2
  exit 2
fi
mkdir -p "$1"
out="$(cd "$1" && pwd)"
case "$ROOT/" in
  "$out"/*) echo "refusing to write the site over the repository" >&2; exit 2 ;;
esac
"$ROOT/tools/build-wasm.sh"
(cd "$ROOT/editor" && { [ -d node_modules ] || npm ci; } && npm run build)
rm -rf "$out"
mkdir -p "$out"
cp -R "$ROOT/gallery/." "$out/"
rm -rf "$out/editor"
cp -R "$ROOT/editor/dist" "$out/editor"
sed -e 's#<meta charset="utf-8">#<meta charset="utf-8">\
<meta name="underpaint-static" content="true">#' \
  -e 's#<title>Underpaint</title>#<title>Underpaint editor: open a design in your browser</title>\
<meta name="description" content="Open an Underpaint design in your browser: layers, auto layout, components and variants, light and dark modes, with live checks. Nothing to install.">\
<link rel="canonical" href="https://apps-for-ai-agents.github.io/underpaint/editor/">\
<meta property="og:type" content="website">\
<meta property="og:site_name" content="Underpaint">\
<meta property="og:title" content="Underpaint editor: open a design in your browser">\
<meta property="og:description" content="Open an Underpaint design in your browser: layers, auto layout, components and variants, light and dark modes, with live checks. Nothing to install.">\
<meta property="og:url" content="https://apps-for-ai-agents.github.io/underpaint/editor/">\
<meta property="og:image" content="https://apps-for-ai-agents.github.io/underpaint/social-preview.png">\
<meta name="twitter:card" content="summary_large_image">\
<meta name="twitter:image" content="https://apps-for-ai-agents.github.io/underpaint/social-preview.png">\
<script data-goatcounter="https://mikamika06.goatcounter.com/count" async src="https://gc.zgo.at/count.js"></script>#' \
  "$ROOT/editor/dist/index.html" > "$out/editor/index.html"
grep -q '<title>Underpaint editor' "$out/editor/index.html"
node "$ROOT/site/build.mjs" "$out"
