#!/bin/bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
asset="$1"
binary="$2"
out="$3"
dir="$out/$asset"
rm -rf "$dir"
mkdir -p "$dir/licenses/fonts" "$dir/licenses/editor"
cp "$binary" "$dir/"
cp "$ROOT/README.md" "$ROOT/LICENSE" "$dir/"
cp "$ROOT/assets/fonts/OFL.txt" "$ROOT"/assets/fonts/licenses/*.txt "$dir/licenses/fonts/"
cp "$ROOT/assets/icons/LICENSE-lucide.txt" "$ROOT/assets/icons/LICENSE-phosphor.txt" "$dir/licenses/"
cp "$ROOT/assets/library/LICENSE.txt" "$dir/licenses/image-library.txt"
cp "$ROOT"/editor/dist/licenses/*.txt "$dir/licenses/editor/"
case "$binary" in
  *.exe) (cd "$out" && 7z a -tzip "$asset.zip" "$asset" >/dev/null) ;;
  *) tar -C "$out" -czf "$out/$asset.tar.gz" "$asset" ;;
esac
