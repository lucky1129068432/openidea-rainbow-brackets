#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
cargo test
cargo build --release --target wasm32-wasip2
mkdir -p dist
cp target/wasm32-wasip2/release/openidea_rainbow_brackets.wasm dist/plugin.wasm
echo "Built dist/plugin.wasm"
