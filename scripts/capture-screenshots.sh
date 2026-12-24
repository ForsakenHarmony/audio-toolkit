#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
output=${1:-target/after}
# Match the workspace test build so both examples reuse its GPUI dependencies.
cargo build --locked --workspace --example capture_measurement --example capture_workspace
examples=${CARGO_TARGET_DIR:-target}/debug/examples
"$examples/capture_measurement" "$output"
"$examples/capture_workspace" "$output"
