# Memory cleanup: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Task:** memory-cleanup

**Goal:** the memory and the repo say only what is true now, solvable warnings are closed, and every field sits where the fantastics put it.

**Architecture:** edits to `memory.json` (rebuilt by `pla-build`), small Rust changes in `src/bin/audit.rs`, local git configuration.

**Tech Stack:** Rust, `pla-build`, `pla-lint`, `pla-audit`, `pla-verify`.

**Spec:** `agents/superpowers/specs/2026-12-11-memory-cleanup-design.md`

**Estimated time:** about 90 min.

## Global Constraints

- Branch `feat/memory-cleanup`; every commit passes `pla-verify` with 0 errors and adds the `primary.changes` entry of the previous commit.
- No closed log entry and no change entry is deleted.

## Tasks

### Task 1: stale text and the zettelkasten link

- [x] Fix the `config.obligatory` example of the user guide, `config.paths.modules.agent_zettelkasten`, the `modules/agent_zettelkasten` local link and `primary.modules`; sweep the memory and the hand-written docs for names that no longer exist; close the log entry of the vault path.

### Task 2: solvable warnings

- [x] Test first: `pla-audit` prints `ok` or `skipped` for secrets and deps; implement; set `core.hooksPath`; close the two log entries.

### Task 3: order

- [x] Review `config.structure`, `primary.structure`, `primary.schema` and the empty folders against the fantastics; move or delete what is out of place; list each change for the pull request.

## Acceptance Criteria

- `pla-verify` gives 0 errors and 30 rules at 5 stars; `pla-audit` shows every level's result.
- `git status` shows no untracked `modules/agent_zettelkasten` in the main checkout.
- `primary.log` has fewer open entries, none deleted.

## When Blocked

- Unsure whether a text is still true: keep it and note it in the pull request.
- Anything that would change a fantastic or `params.yaml`: stop and ask the user.

## Delivery

- Push the branch and open a pull request into `develop` (authorized by the user for every task), listing every change of task 3.
