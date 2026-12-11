# Memory cleanup: design

**Task:** memory-cleanup

Date: 2026-12-11. Status: approved by the user (short design).

## Context and why

The repo changed fast today (Superpowers, the fantastics in config, PRDs, features as tasks), and some text still describes earlier states, some warnings stay open though they can be solved, and some fields may be out of place under the current fantastics. The user wants the memory cleaned of earlier states and the repo reviewed and ordered by the current fantastics, keeping the history.

## Goals

- No text in the memory or in the hand-written docs names a path, field, role or value that no longer exists.
- The zettelkasten module points at the real vault, and `pla-build` builds its link as a local, git-ignored link.
- The open warnings that can be solved now are solved and closed in `primary.log`.
- Every field and folder is where Where things go, Write order, No duplication and Lean memory put it; each change is listed in the pull request.

## Non-goals

- Deleting history: closed entries of `primary.log` and the entries of `primary.changes` stay.
- Changing any fantastic, or `params.yaml`.
- Converting the two designs and plans written before the PRD template.

## Anti-goals

- Losing information that is still true.
- A cleanup that weakens a check to pass.

## Decisions (do not ask)

- Option 1 of the user: only what is false, stale or solvable now.
- `config.paths.modules.agent_zettelkasten` is `../../agent_zettelkasten` (relative to `modules/`), and `modules/agent_zettelkasten` is a `local` symlink entry of `config.structure`.
- `git config core.hooksPath agents/hooks` is set in this clone (local repository config, shared by the worktrees).
- `pla-audit` prints `ok` or `skipped` for every level it runs.
- Warnings that depend on outside tools stay open: the guard and shell writes, CaDiCaL maintenance, references read from the memory, the line budget at `low`.

## Constraints

- Generated files change only through `memory.json` and `pla-build`.

## Approaches

- Chosen: one task, fixing by kind (stale text, solvable warnings, order), each kind its own commit. Rejected: deleting history (the user's option 2).
