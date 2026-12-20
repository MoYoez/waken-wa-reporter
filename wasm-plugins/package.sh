#!/usr/bin/env bash
# Builds every plugin into dist/<id>/ and dist/<id>-<version>.zip.
# The zip holds plugin.yaml at its root, as the client expects.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --target wasm32-wasip1
rm -rf dist
mkdir -p dist
for manifest in */plugin.yaml; do
  plugin="$(dirname "$manifest")"
  id="$(sed -n 's/^id: //p' "$manifest")"
  version="$(sed -n 's/^version: //p' "$manifest")"
  out="dist/$id"
  mkdir -p "$out"
  cp "$manifest" "$out/plugin.yaml"
  cp "target/wasm32-wasip1/release/${plugin//-/_}.wasm" "$out/plugin.wasm"
  if [ -d "$plugin/ui" ]; then cp -r "$plugin/ui" "$out/ui"; fi
  (cd "$out" && zip -qr "../$id-$version.zip" .)
done
