#!/usr/bin/env bash
# Claude Code SessionStart hook (config.hooks.claude): checks the brain at run time and adds to
# the context the memory level and what can be recalled on demand (`pla-recall --session`).
root="${CLAUDE_PROJECT_DIR:-$(git rev-parse --show-toplevel)}"
# The binary: $CARGO_TARGET_DIR, else the root's target/, else (in a worktree) the main checkout's.
target="${CARGO_TARGET_DIR:-$root/target}"
if [ ! -x "$target/release/pla-recall" ]; then
    common="$(git -C "$root" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)"
    [ -n "$common" ] && target="$(dirname "$common")/target"
fi
bin="$target/release/pla-recall"
if [ ! -x "$bin" ]; then
    echo "session-recall: $bin not built (cargo build --release); the brain was not checked" >&2
    exit 0
fi
cd "$root" && exec "$bin" --session
