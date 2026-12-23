#!/bin/bash
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
cd "$ROOT"
cargo build --release --target wasm32-unknown-unknown -p underpaint-wasm
OUT="$TARGET/wasm32-unknown-unknown/release/underpaint_wasm.wasm"
OPT="${WASM_OPT:-wasm-opt}"
if command -v "$OPT" >/dev/null 2>&1; then
  "$OPT" -Oz --enable-bulk-memory --enable-bulk-memory-opt --enable-sign-ext --enable-mutable-globals \
    --enable-nontrapping-float-to-int --enable-reference-types --enable-multivalue --enable-simd \
    "$OUT" -o "$OUT.opt"
  mv "$OUT.opt" "$OUT"
else
  echo "wasm-opt not found: the wasm is left unoptimised (install binaryen)" >&2
fi
ls -l "$OUT"
