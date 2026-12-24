#!/usr/bin/env bash
# Builds what the server sends to browsers: the page and the client as WebAssembly.
#
#   tools/build-web.sh <folder to put it in>
#
# Needs cargo with the target wasm32-unknown-unknown, wasm-opt, and wasm-bindgen in the version that
# crates/stars-web/Cargo.toml names.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:?usage: tools/build-web.sh <folder to put it in>}
target=${CARGO_TARGET_DIR:-target}

cargo build --release --package stars-web --target wasm32-unknown-unknown
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
  "$target/wasm32-unknown-unknown/release/stars_web.wasm"
wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
  --enable-reference-types --enable-multivalue --enable-mutable-globals \
  -o "$out/stars_web_bg.wasm" "$out/stars_web_bg.wasm"
cp web/* assets/icon.svg "$out"
