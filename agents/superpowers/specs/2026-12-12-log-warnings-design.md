# Handle the open warnings of the log: design

**Task:** log-warnings

Date: 2026-12-12. Status: approved by the user (short design; "sigue sin sandbox").

## Context and why

`agents/LOG.md` has four open warnings. The user asked to try to handle them. Two can be solved in the repo now; two stay open with their decision written down.

## Goals

- The `references` check of `src/fantastic.rs`: a backticked path accepted only because it lies under a folder of `config.structure` must also exist on disk (relative to the repo root). The log entry `plalast::fantastic references` is closed.
- AGENTS.md at `mem_level` `low` gets at least 10 lines of margin under `config.lint.max_lines` (110 of 120 or fewer), by shorter wording. The log entry `config.lint.max_lines` is closed.
- The entries `pla-build --guard` and `Cargo.toml (cadical 0.1.16)` stay open, with their descr updated: no sandbox for now (user decision, 2026-12-12); `cadical-sys` 0.8 (cxx, no libclang, CaDiCaL 2.x) noted as a possible migration.

## Non-goals

- No Claude Code sandbox; no change to `params.yaml`; no migration of the SAT crate.

## Anti-goals

- Gaining lines by gaming the count (joining a rule and its Formula on one line, very long lines, moving rules out of the always-on docs) instead of saying the same in fewer words.
- Changing the meaning of a rule or any proposition of `config.fantastics`, or weakening a test.
- A reference check that now passes the existing tests only because the fixtures were loosened.

## Decisions (do not ask)

- No sandbox (the user, 2026-12-12). The params stay as they are.
- Existence on disk is checked only for tokens accepted through a listed folder; exact paths of `config.structure` are already checked elsewhere.
- The margin target is 110 lines at `low`.

## Constraints

- Generated files change only through `memory.json` and `pla-build`; `pla-verify` 0 errors on every commit; Rust-only.
- To measure the `low` level without touching `params.yaml`, build a throwaway copy in `agents/workspace/` with `config.mem_level: low`.

## Approaches

- References: (chosen) check the disk from the repo root for folder-prefix tokens; rejected: listing every file in the memory, which duplicates the disk.
- Line budget: (chosen) shorter wording of the longest always-on texts at `low`; rejected: raising `max_lines` (a param, not asked) and render tricks (anti-goal).
- Guard of shell writes: (chosen by the user) keep it open, no sandbox.
