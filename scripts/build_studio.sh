#!/bin/sh
# Builds the web version of the studio into the site's public/studio folder.
# Needs the wasm-bindgen CLI in the version that Cargo.lock names.
# Usage: scripts/build_studio.sh [path to sixteenbit-react]
set -eu
cd "$(dirname "$0")/.."
site="${1:-../sixteenbit-react}/public/studio"
[ -f "$site/index.html" ] || { echo "No studio page in $site" >&2; exit 1; }

cargo build --bin editor --profile wasm-release --target wasm32-unknown-unknown \
  --no-default-features --features gui
wasm-bindgen --target web --no-typescript --out-dir "$site" --out-name editor \
  target/wasm32-unknown-unknown/wasm-release/editor.wasm

# The page asks for both files by this version, so a cached script never meets a newer engine.
version=$(cat "$site/editor.js" "$site/editor_bg.wasm" | shasum -a 256 | cut -c1-10)
sed -E "s/(editor\.js|editor_bg\.wasm)\?v=[0-9a-f]+/\1?v=$version/" "$site/index.html" > "$site/index.html.new"
mv "$site/index.html.new" "$site/index.html"
echo "Studio $version written to $site"
