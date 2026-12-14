# Features as tasks: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Task:** features-as-tasks

**Goal:** `primary.features` records the tasks of the project with their final commit, status and PRD.

**Architecture:** data in `memory.json`, the shape checked in `pla-lint` (`lint_plain_data`), the table of `agents/FEATURES.md` and the line of `pla-recall` extended.

**Tech Stack:** Rust, `pla-build`, `pla-lint`, `pla-verify`.

**Spec:** `agents/superpowers/specs/2026-12-11-features-as-tasks-design.md`

**Estimated time:** about 30 min.

## Global Constraints

- Branch `feat/features-as-tasks`; every commit passes `pla-verify` with 0 errors and adds the `primary.changes` entry of the previous commit.

## Tasks

### Task 1: the tasks in `primary.features`

- [x] Test in `src/bin/lint.rs` `features_carry_commit_and_prd`: a non-string `commit`, an unknown commit and a missing PRD file are errors; empty strings pass. Run it, see it fail.
- [x] Extend `lint_plain_data`; add `commit` and `prd` to the five entries; the table header `["Task", "Description", "Status", "Commit", "PRD"]`; the schema description; `pla-recall` shows commit and PRD.
- [x] `pla-build`, `pla-verify` → 0 errors; commit.

## Acceptance Criteria

- `agents/FEATURES.md` lists five tasks with their status, commit and PRD; `feature_5` links `agents/superpowers/prds/PRD_prd-per-task.md`.
- `pla-lint` rejects a made-up commit or PRD path in a feature.

## When Blocked

- A check fails: find the cause, never weaken the check; anything outside the repo, a push to `develop` or `main` or a merge: ask the user.

## Delivery

- Push the branch and open a pull request into `develop` (authorized by the user for every task).
