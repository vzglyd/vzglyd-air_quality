#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

echo "Building air-quality sidecar..."
cargo build --manifest-path "$SCRIPT_DIR/sidecar/Cargo.toml" --target wasm32-wasip1 --release
cp "$SCRIPT_DIR/target/wasm32-wasip1/release/air-quality-sidecar.wasm" "$SCRIPT_DIR/sidecar.wasm"
SIDECAR_SIZE=$(wc -c < "$SCRIPT_DIR/sidecar.wasm")
echo "Done: sidecar.wasm (${SIDECAR_SIZE} bytes)"

echo "Building air_quality_slide.wasm..."
cargo build --target wasm32-wasip1 --release
cp "target/wasm32-wasip1/release/air_quality_slide.wasm" air_quality_slide.wasm
ln -sfn air_quality_slide.wasm slide.wasm
ln -sfn air_quality_slide.json manifest.json
SLIDE_SIZE=$(wc -c < "air_quality_slide.wasm")
echo "Done: air_quality_slide.wasm (${SLIDE_SIZE} bytes)"

echo "Packing air_quality.vzglyd..."
rm -f air_quality.vzglyd
zip -X -0 -r air_quality.vzglyd manifest.json slide.wasm sidecar.wasm assets/
VZGLYD_SIZE=$(wc -c < air_quality.vzglyd)
echo "Done: air_quality.vzglyd (${VZGLYD_SIZE} bytes)"
echo "Run with:"
echo "  cargo run --manifest-path ../vzglyd-native/Cargo.toml -- --scene ../lume-air_quality"
