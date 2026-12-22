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
sed 's#href="editor/index\.html?doc=#href="editor/?doc=#g' "$ROOT/gallery/index.html" > "$out/index.html"
sed 's#<meta charset="utf-8">#<meta charset="utf-8">\
<meta name="underpaint-static" content="true">#' "$ROOT/editor/dist/index.html" > "$out/editor/index.html"
