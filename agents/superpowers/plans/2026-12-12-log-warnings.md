# Handle the open warnings of the log: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Task:** log-warnings

**Goal:** the two warnings that can be solved now are closed; the other two are open with their decision written.

**Architecture:** `src/fantastic.rs` (`is_listed_path`, `references` and its tests), `memory.json` (always-on texts, `primary.log`, `primary.changes`).

**Tech Stack:** Rust, `pla-build`, `pla-lint`, `pla-verify`.

**Spec:** `agents/superpowers/specs/2026-12-12-log-warnings-design.md`

**Estimated time:** about 45 min.

## Global Constraints

- Branch `feat/log-warnings` in the worktree `agents/workspace/worktrees/log-warnings`; every commit passes `pla-verify` with 0 errors and adds the `primary.changes` entry of the previous commit.

## Tasks

### Task 1: folder-prefix references must exist on disk

- [x] Step 1: in the test `references_must_point_at_something_that_exists`, add a bad case: a backticked path under a listed folder that does not exist on disk (e.g. `agents/no-such-file.md`) must give an error; keep the good cases pointing at files that exist. Run `cargo test references` → FAIL.
- [x] Step 2: make `is_listed_path` (or `references`) require that a token accepted only through a listed folder exists relative to the repo root (use how the crate already finds the root; if it has none, the directory of `memory.json` / the current dir as `pla-lint` uses it). `cargo test` → PASS; `pla-verify` → 0 errors (if a real rule text references a missing file, fix the text).
- [x] Step 3: close the log entry `plalast::fantastic references` (status closed, descr says how it was solved); `pla-build`; commit `fix(fantastic): folder references must exist on disk`.

### Task 2: margin under the line budget at low

- [x] Step 1: measure AGENTS.md (and every always-on doc) at `low` in a throwaway copy under `agents/workspace/` with `config.mem_level: low`; note the count (expected 116 of 120).
- [x] Step 2: shorten the wording of the always-on texts shown at `low` in `memory.json` (same meaning, no proposition of `config.fantastics` changed) until the count is 110 or less; rebuild the copy and remeasure.
- [x] Step 3: close the log entry `config.lint.max_lines` with the new count; `pla-build`; `pla-verify` → 0 errors, 30 rules at 5; commit `docs(memory): shorter always-on texts, margin at low`.

### Task 3: the two warnings that stay open

- [x] Step 1: update the descr of the log entry `pla-build --guard`: no sandbox by decision of the user (2026-12-12), the rule Write only inside the root still protects; status open.
- [x] Step 2: update the descr of `Cargo.toml (cadical 0.1.16)`: `cadical-sys` 0.8 (cxx, no libclang, CaDiCaL 2.x) is a possible migration; status open.
- [x] Step 3: `pla-build`; `pla-verify` → 0 errors; commit `docs(log): open warnings with their decision`.

## Acceptance Criteria

- `cargo test references` has a case where a missing file under a listed folder is an error.
- At `low`, the always-on docs have 110 lines or fewer; `params.yaml` is unchanged (`git diff develop -- params.yaml` is empty).
- `agents/LOG.md` shows the two entries closed and the other two open with the new descr.
- `pla-verify`: 0 errors; 30 rules at 5 stars.

## When Blocked

- 110 lines cannot be reached without changing meaning: stop at the best honest count, keep the log entry open with the new count, and report it.
- The repo root cannot be found from `references`: pass it in the same way `pla-lint` finds it; never skip the check.

## Delivery

- Each task reviewed by `plalast-reviewer` before the next; a whole-branch review at the end; then push the branch and open a pull request into `develop` (authorized by the user for every task).
