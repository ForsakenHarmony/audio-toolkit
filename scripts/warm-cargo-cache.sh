#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

# T3 clones the primary checkout's target/ into each new worktree.
git_dir=$(git rev-parse --path-format=absolute --git-common-dir)
primary=$(dirname "$git_dir")
if [ "$git_dir" != "$primary/.git" ] || [ ! -f "$primary/Cargo.toml" ]; then
    echo "Cannot identify the primary Cargo workspace. Refusing to clean." >&2
    exit 1
fi

export CARGO_TARGET_DIR="$primary/target"
echo "Cleaning and rebuilding $CARGO_TARGET_DIR"
cargo clean
cargo build --workspace --locked
cargo check --workspace --locked
cargo test --workspace --locked --no-run
cargo clippy --workspace --all-targets --locked
