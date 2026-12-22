#!/bin/bash
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
cd "$ROOT"
cargo build --release --target wasm32-unknown-unknown -p underpaint-wasm
mkdir -p editor/public
cp "$TARGET/wasm32-unknown-unknown/release/underpaint_wasm.wasm" editor/public/underpaint.wasm
ls -l editor/public/underpaint.wasm
