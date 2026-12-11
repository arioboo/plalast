# Remove the empty module folders: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Task:** remove-empty-modules

**Goal:** no empty module folder and no feature that is not a task of this repo.

**Architecture:** `memory.json` (paths, structure, definitions, features), `src/lib.rs` (`MODULE_KINDS`, `PRIMARY_KEYS`), `src/bin/lint.rs` (the rules and connectors checks).

**Tech Stack:** Rust, `pla-build`, `pla-lint`, `pla-verify`.

**Spec:** `agents/superpowers/specs/2026-12-11-remove-empty-modules-design.md`

**Estimated time:** about 30 min.

## Global Constraints

- Branch `feat/remove-empty-modules`; every commit passes `pla-verify` with 0 errors and adds the `primary.changes` entry of the previous commit.

## Tasks

### Task 1: delete the two kinds and feature_2

- [x] Delete the folders, the `.claude/rules` link, their entries in `config.paths.modules`, `config.structure` and `primary.structure`, `primary.rules`, the `rules`/`connectors` kinds and the lint code only they use; rewrite `primary.connectors.definition`; delete `feature_2`; add `feature_8`.
- [x] `pla-build`, `pla-verify` → 0 errors; commit.

## Acceptance Criteria

- `agents/rules`, `agents/mcp` and `.claude/rules` do not exist, and `pla-build --check` is clean.
- `agents/MCP.md` still lists the candidates; `agents/FEATURES.md` has no `feature_2`.

## When Blocked

- A test that names the removed kinds: change its fixture to a kind that exists, never weaken its assertion.

## Delivery

- Push the branch and open a pull request into `develop` (authorized by the user for every task).
