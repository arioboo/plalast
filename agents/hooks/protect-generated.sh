#!/usr/bin/env bash
# Claude Code PreToolUse hook (config.hooks.claude): denies Edit/Write on files that pla-build
# generates from the brain (memory.json, params.yaml) and writes outside the repo root. The decision
# is made by `pla-build --guard`, which reads the hook payload on stdin. If pla-build is not built yet, it warns and lets the edit through.
root="${CLAUDE_PROJECT_DIR:-$(git rev-parse --show-toplevel)}"
# The binary: $CARGO_TARGET_DIR, else the root's target/, else (in a worktree) the main checkout's.
target="${CARGO_TARGET_DIR:-$root/target}"
if [ ! -x "$target/release/pla-build" ]; then
    common="$(git -C "$root" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)"
    [ -n "$common" ] && target="$(dirname "$common")/target"
fi
bin="$target/release/pla-build"
if [ ! -x "$bin" ]; then
    echo "protect-generated: $bin not built (cargo build --release); not guarding" >&2
    exit 1
fi
exec "$bin" --guard
