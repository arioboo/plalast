# Remove the empty module folders: design

**Task:** remove-empty-modules

Date: 2026-12-11. Status: approved by the user (short design).

## Context and why

`agents/rules/` and `agents/mcp/` have held only a `.gitkeep` since the repo began: two module kinds (`rules`, `connectors`) that never got a module. Write order says delete what is not needed. `feature_2` (agent-zettelkasten) is not a task of this repo: the vault is an external module.

## Goals

- `agents/rules/`, `agents/mcp/` and the `.claude/rules` link are gone, with every field, registry entry and check that exists only for them.
- `feature_2` is gone from `primary.features`; the other features keep their numbers.
- The MCP candidates (`primary.connectors.candidates`, shown in `agents/MCP.md`) stay, described as candidates with no config in the repo.

## Non-goals

- No change to `primary.modules.agent_zettelkasten` or its link.
- No renumbering of the features.

## Anti-goals

- A check left pointing at a folder that no longer exists.

## Decisions (do not ask)

- The module kinds become `skills`, `agents` and `guides`.
- `primary.rules` is deleted; `primary.connectors` keeps `definition` (rewritten) and `candidates`.
- This task is recorded as `feature_8`.

## Constraints

- Generated files change only through `memory.json` and `pla-build`.

## Approaches

- Chosen: delete the two kinds everywhere. Rejected: keep them for a future use, which Write order and Lean memory advise against.
