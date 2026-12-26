#!/usr/bin/env bash
# Builds the component, checks and tests the package and packs cutters.zip (without tests).
set -euo pipefail
cd "$(dirname "$0")"
CLI="${SOLIDCRAFT_CLI:-solidcraft-cli}"
(cd crate && cargo test --quiet && cargo build --release --target wasm32-unknown-unknown)
wasm-tools component new crate/target/wasm32-unknown-unknown/release/cutters.wasm -o cutters/cutters.wasm
"$CLI" plugin check cutters
"$CLI" plugin test cutters --require-cases
SOLIDCRAFT_CLI="$CLI" node scripts/check-reuse.mjs cutters
rm -f cutters.zip
(cd cutters && zip -rq ../cutters.zip plugin.json cutters.wasm icons)
echo "done: cutters.zip"
