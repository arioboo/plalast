# A PRD per task: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repo the implementer is `plalast-implementer` and the reviewer `plalast-reviewer`.

**Task:** prd-per-task

**Goal:** every `feat/<task>` branch has a generated, self-sufficient `agents/superpowers/prds/PRD_<task>.md`, built from its design, its plan and the fantastics, and the repo enforces it.

**Architecture:** a new library module `src/prd.rs` finds the tasks (plans with a `**Task:**` line), checks the template headings and renders the PRD; `pla-build` adds one generated file per task, `pla-lint` checks the template and the current branch, and the dynamic premise "Superpowers workflow" requires the PRD.

**Tech Stack:** Rust (serde_json), the repo tools `pla-build`, `pla-lint`, `pla-verify`.

**Spec:** `agents/superpowers/specs/2026-12-11-prd-per-task-design.md`

**Estimated time:** about 240 min (4 h): task 1 90 min, task 2 40 min, task 3 40 min, task 4 40 min, task 5 30 min.

## Global Constraints

- Work in the worktree `agents/workspace/worktrees/prd-per-task`, branch `feat/prd-per-task`, with `CARGO_TARGET_DIR` set to the main checkout's `target/`.
- Every commit passes `cargo run --release --bin pla-verify` with 0 errors and 30 or more rules at 5 stars; check its exit code before committing.
- Every commit adds the `primary.changes` entry of the previous commit of the branch.
- Never edit a generated file; the PRD of this task is produced by `pla-build`.
- Heading strings are exact: design `## Context and why`, `## Goals`, `## Non-goals`, `## Anti-goals`, `## Decisions (do not ask)`, `## Constraints`, `## Approaches`; plan `## Global Constraints`, `## Tasks`, `## Acceptance Criteria`, `## When Blocked`, `## Delivery`.
- PRD closing sentence, verbatim: "The PRD is an alternative way of working: if the flow of design + plan with subagents fails, only the PRD is handed to an agent, and it must be able to complete the task without asking."

## Review Focus

1. A plan with `**Task:** x` whose design `*-x-design.md` is missing, or whose design or plan lacks a required heading: `pla-build` errors naming the file and the heading.
2. A `**Preferential:**` id that is not a fantastic, or names an obligatory one: `pla-build` errors.
3. A design or plan edited after the PRD was built: `pla-build --check` reports the PRD stale.
4. On branch `feat/x` with no plan for `x`: `pla-lint` errors; on `develop` or `fix/y`: nothing; outside git: a skip line.
5. A hand edit of a PRD: the guard hook denies it, like any generated file.

## Tasks

### Task 1: `src/prd.rs`, the template and the renderer

**Files:** Create `src/prd.rs` (with unit tests); Modify `src/lib.rs` (`pub mod prd;`).

**Interfaces:**
- Produces: `pub struct Docs { pub task: String, pub design: String, pub plan: String }` (paths relative to the root, and their texts read by the caller); `pub fn find(root: &Path) -> Result<Vec<(String, PathBuf, PathBuf)>, String>` (task, design path, plan path, from `agents/superpowers/plans/*.md` with a `**Task:**` line, sorted by task); `pub fn section(text: &str, heading: &str) -> Option<String>` (body under `## heading` up to the next `## `); `pub fn missing(text: &str, headings: &[&str]) -> Vec<String>`; `pub const DESIGN_HEADINGS`, `pub const PLAN_HEADINGS`; `pub fn render(cfg: &Value, task: &str, design: &str, plan: &str) -> Result<String, String>`.

- [x] Step 1: tests `section_takes_the_body_up_to_the_next_heading`, `missing_lists_absent_headings`, `render_has_every_part_in_order` (a fixture design and plan, two fantastics obligatory and one preferential named, one not named: the output contains the titles in the template order, both obligatory explanations with their `Formula:` lines, the named preferential, not the other, and ends with the closing sentence), `render_rejects_unknown_preferential`; run `cargo test --lib prd` → FAIL.
- [x] Step 2: implement; `cargo test --lib prd` → PASS; `pla-verify` → 0 errors.
- [x] Step 3: commit `feat(prd): template and renderer of the PRD of a task`.

### Task 2: `pla-build` writes the PRDs

**Files:** Modify `src/bin/build.rs` (`wanted`: for each task of `prd::find`, `add_file("agents/superpowers/prds/PRD_<task>.md", render(...))`, errors from Review Focus 1 and 2 stop the build), `memory.json` (`config.structure`: `agents/superpowers/prds/` dir with `.gitkeep`; `primary.structure` description).

- [x] Step 1: test in `src/bin/build.rs` `prds_are_built_from_design_and_plan` (a temp root with one design and plan: `wanted` has the PRD file; without the design: error naming it); run → FAIL.
- [x] Step 2: implement; `pla-build`; `agents/superpowers/prds/PRD_prd-per-task.md` appears; `pla-build --check` clean; editing this plan without rebuilding makes `--check` fail (Review Focus 3), then rebuild.
- [x] Step 3: `pla-verify` → 0 errors; commit `feat(build): one generated PRD per task`.

### Task 3: `pla-lint` checks the branch

**Files:** Modify `src/bin/lint.rs` (`lint_modules`: on branch `feat/<task>` from `git rev-parse --abbrev-ref HEAD`, require the task in `prd::find` and its PRD file; other branches nothing; no git → a warning saying it was skipped).

- [x] Step 1: test `a_feat_branch_needs_its_prd` with a pure helper `branch_findings(branch: Option<&str>, tasks: &[String], root: &Path) -> Vec<String>`; run → FAIL.
- [x] Step 2: implement; `pla-verify` → 0 errors (this branch has its PRD); commit `feat(lint): a feat branch needs its PRD`.

### Task 4: the rule, the atom and the skill

**Files:** `memory.json` (`config.fantastics.superpowers-workflow`: text adds the template, the PRD and the closing sentence; proposition gains `& (plan_written -> prd_generated)`; new `text_hash`; `notes`; atom `prd_generated` in `config.atoms`), `agents/skills/plalast-task-docs/SKILL.md` (hand-written: the template headings, the `**Task:**` and `**Preferential:**` lines, where files go, that `pla-build` makes the PRD), `primary.schema`/structure entries as needed.

- [x] Step 1: `pla-lint memory` shows the clause stale after the text edit (→ FAIL as expected), store the new hash; `pla-verify` → 0 errors, the rule at 5 stars.
- [x] Step 2: commit `feat(formal): Superpowers workflow requires the PRD`.

### Task 5: close

- [x] Step 1: rebuild; read `PRD_prd-per-task.md` as a fresh agent would: every section filled, nothing points outside it without saying what it is.
- [x] Step 2: final review of the branch; superpowers:finishing-a-development-branch.

## Acceptance Criteria

- `agents/superpowers/prds/PRD_prd-per-task.md` exists, is generated, and holds every section of the template in order with the closing sentence.
- `pla-build --check` fails after a design or plan edit until `pla-build` runs.
- `pla-lint` fails on a `feat/<task>` branch without its PRD and passes on this branch.
- "Superpowers workflow" names the PRD in text and proposition and stays at 5 stars; `pla-verify` gives 0 errors.
- The two older designs and plans are untouched and have no PRD.

## When Blocked

- A check fails: use superpowers:systematic-debugging; never weaken the check.
- A decision the design does not settle: take the smallest choice that satisfies the design, write it down as a ruling (what you decided, why, what it costs if wrong) for the final report, and go on.
- Anything that would touch `params.yaml`, write outside the repo root, push, merge or open a pull request: stop and ask the user.

## Delivery

- Commits on `feat/prd-per-task`, each passing `pla-verify`, with their `primary.changes` entries.
- A final review of the whole branch, then superpowers:finishing-a-development-branch, which asks the user how to integrate.
