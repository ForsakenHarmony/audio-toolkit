#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

# T3 clones the primary checkout's target/ into each new worktree.
git_dir=$(git rev-parse --path-format=absolute --git-common-dir)
export CARGO_TARGET_DIR="$(dirname "$git_dir")/target"
echo "Warming $CARGO_TARGET_DIR"

cargo build --workspace --locked
cargo check --workspace --locked
cargo test --workspace --locked --no-run
cargo clippy --workspace --all-targets --locked
