#!/bin/sh
set -eu

fail() {
    echo "$*" >&2
    exit 1
}

check_primary() {
    changes=$(git status --porcelain --untracked-files=normal)
    [ -z "$changes" ] || fail "The primary checkout has local changes."
    head=$(git rev-parse HEAD)
    [ "$head" = "$1" ] || fail "The primary revision changed unexpectedly."
}

update_primary() {
    git fetch origin refs/heads/main:refs/remotes/origin/main
    after=$(git rev-parse refs/remotes/origin/main)
    [ "$revision" != "$after" ] || return 0
    git merge-base --is-ancestor "$revision" "$after" ||
        fail "The primary checkout cannot fast-forward to origin/main."

    branch=$(git branch --show-current)
    if [ -d .jj ] && { [ -z "$branch" ] || [ "$branch" = main ]; }; then
        # In a colocated jj checkout, Git HEAD should be the sole parent of @.
        parent=$(jj log --no-graph -r '@ & empty() & description(exact:"")' \
            -T 'parents.map(|p| p.commit_id()).join(" ")')
        [ "$parent" = "$revision" ] || fail "Expected an empty, undescribed jj change."
        jj new "$after"
    elif [ "$branch" = main ] && [ ! -e .jj ]; then
        git merge --ff-only "$after"
    else
        fail "Expected Git main or a colocated jj checkout. Update the primary manually."
    fi
    revision=$after
    check_primary "$revision"
}

prune_debug() {
    debug=$CARGO_TARGET_DIR/debug
    [ -d "$debug" ] || return 0
    if ! command -v cargo-autoprune >/dev/null; then
        echo "Skipping cleanup. Install cargo-autoprune with cargo install --locked cargo-autoprune." >&2
        return 0
    fi
    cargo autoprune --max-size "${max_gib}G" "$@" "$debug"
}

complete_capture() {
    for name in $images; do
        [ -s "$1/$name.png" ] || return 1
    done
}

warm_screenshots() {
    # A linked worktree can have newer tooling than the revision being warmed.
    if [ ! -e ./scripts/capture-screenshots.sh ]; then
        echo "Skipping screenshots. Primary revision $revision has no capture script." >&2
        return 0
    fi

    cache=$common/audio-toolkit-screenshots
    images="measurement-default measurement-minimum demo-default demo-minimum"
    mkdir -p "$cache"
    if [ -f "$cache/revision" ] && [ "$(cat "$cache/revision")" = "$revision" ] &&
        complete_capture "$cache"; then
        echo "Reusing screenshots for $revision in $cache"
        return
    fi

    # Keep the previous baseline until all four renders have succeeded.
    staging=$(mktemp -d "$cache/capture.XXXXXXXX")
    trap 'rm -rf "$staging"' EXIT
    ./scripts/capture-screenshots.sh "$staging"
    complete_capture "$staging" || fail "Incomplete capture. Keeping the last baseline."
    check_primary "$revision"
    echo "$revision" > "$staging/revision"
    rm -f "$cache/revision"
    for name in $images; do
        mv "$staging/$name.png" "$cache/"
    done
    mv "$staging/revision" "$cache/"
    echo "Saved screenshots for $revision in $cache"
}

update=false
screenshots=true
dry_run=false
max_gib=10
while [ "$#" -gt 0 ]; do
    case "$1" in
        --update) update=true ;;
        --skip-screenshots) screenshots=false ;;
        --dry-run) dry_run=true ;;
        --max-debug-gib)
            max_gib=${2-}
            case "$max_gib" in
                ''|0*|*[!0-9]*) fail "--max-debug-gib requires a positive integer." ;;
            esac
            shift ;;
        -h|--help)
            echo "Usage: $0 [--update] [--max-debug-gib N] [--skip-screenshots] [--dry-run]"
            echo "With --dry-run, only preview cleanup. No update, build or rendering."
            exit 0 ;;
        *) fail "Unknown option $1. Use --help for usage." ;;
    esac
    shift
done

cd "$(dirname "$0")/.."
common=$(git rev-parse --path-format=absolute --git-common-dir)
primary=$(dirname "$common")
[ "$common" = "$primary/.git" ] && [ -f "$primary/Cargo.toml" ] ||
    fail "Cannot identify the primary Cargo workspace."
cd "$primary"

# macOS and Linux both release the lock when this descriptor closes.
exec 9>>"$common/warm-cargo-cache.lock"
if command -v flock >/dev/null; then flock 9; else lockf 9; fi

revision=$(git rev-parse HEAD)
check_primary "$revision"
if "$update" && ! "$dry_run"; then update_primary; fi

# T3 clones the primary target into new worktrees. Never clean the entire cache.
export CARGO_TARGET_DIR="$primary/target"
export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR"
[ ! -L target ] && [ ! -L target/debug ] || fail "Refusing to prune a symlinked Cargo directory."
if "$dry_run"; then
    prune_debug --dry-run
    exit 0
fi

echo "Warming $CARGO_TARGET_DIR from $revision"
cargo build --workspace --locked
cargo check --workspace --locked
cargo test --workspace --locked --no-run
cargo clippy --workspace --all-targets --locked
check_primary "$revision"
if "$screenshots"; then warm_screenshots; fi
prune_debug
