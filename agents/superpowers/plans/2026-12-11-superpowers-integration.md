# Superpowers integration: plan

Spec: `agents/superpowers/specs/2026-12-11-superpowers-integration-design.md`. Execution: native (inline), because the new subagents do not exist yet; one commit per task, each with its `primary.changes` entry; final whole-branch review by `plalast-reviewer`, then `finishing-a-development-branch`.

Global constraints: never edit a generated file (change `memory.json`, run `pla-build`); never weaken a check; the 28 other formal rules stay as they are; nothing outside the repo root; no push, merge or pull request without asking.

- [ ] Task 1: worktree `agents/workspace/worktrees/superpowers-integration` on branch `feat/superpowers-integration` from `develop`; this spec and plan; `agents/superpowers/` with `specs/` and `plans/` in `config.structure` and `primary.structure`.
- [ ] Task 2: `params.yaml` `config.subagent_cycle: "implementer-reviewer"`; the cycle text of `src/bin/recall.rs` names the Superpowers fix loop and drops the formalization entry point and "git stays with the orchestrator".
- [ ] Task 3: `plalast-writer.md` -> `plalast-implementer.md` (absorbs `plalast-debug.md`, which is removed); `plalast-verifier.md` -> `plalast-reviewer.md`; at most one `opus` (the reviewer).
- [ ] Task 4: Master architecture: new text and formula, new `text_hash`, atoms (`subagent_commits_only` in, unused ones out); the literal formula in the test of `src/formal.rs`.
- [ ] Task 5: new dynamic premise "Superpowers workflow": item, clause, atoms, `solved_by` (unverified-knowledge, wasted-effort); AGENTS.md within `config.lint.max_lines`.
- [ ] Task 6: `.superpowers` link to `agents/workspace/superpowers`, its target created by `pla-build` when missing; `sdd-workspace` writes through it.
- [ ] Task 7: `pla-build`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `pla-verify` (30 rules at 5/5); final review; finish the branch.
