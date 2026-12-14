# Features as tasks: design

**Task:** features-as-tasks

Date: 2026-12-11. Status: approved by the user (small change: short design).

## Context and why

The memory has no field for the tasks of the project. `primary.features` (`feature_<n>` -> `{descr, status}`) is the closest one, so the user wants it used as the list of tasks: each entry also records its final commit and the path to its PRD, and the three tasks done today are added.

## Goals

- Every entry of `primary.features` is a task `{descr, status, commit, prd}`.
- Three new entries, all `done`: Superpowers integration (final commit `48e500e`, no PRD), the fantastics in config (`2882eaf`, no PRD), a PRD per task (`1a36a00`, `agents/superpowers/prds/PRD_prd-per-task.md`).
- `agents/FEATURES.md` shows the commit and the PRD.

## Non-goals

- No rename of `primary.features` and no new field.
- No search for the final commit of `feature_1` or `feature_2`.

## Anti-goals

- A commit or a PRD path that does not exist in the repo.

## Decisions (do not ask)

- `feature_1` and `feature_2` keep empty `commit` and `prd`; the two tasks done before PRDs existed have an empty `prd`.
- Keys stay `feature_<n>`; the new ones are `feature_3` to `feature_5`.
- `pla-lint` checks that `commit` and `prd` are strings, that a non-empty `commit` is a real commit and that a non-empty `prd` is a file of the repo.

## Constraints

- `agents/FEATURES.md` is generated: only `memory.json` changes, then `pla-build`.

## Approaches

- Chosen: extend `primary.features` in place, as the user asked. Rejected: a new `primary.tasks` field beside it, which would duplicate it.
