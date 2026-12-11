---
name: plalast-task-docs
description: Use when writing the design or the plan of a plalast task with Superpowers (brainstorming, writing-plans): the fixed headings, the Task and Preferential lines and the file names that let pla-build generate the task's PRD.
---

# The design, the plan and the PRD of a plalast task

A fresh agent should be able to finish a task from one file, without asking. That file is the task's PRD, `agents/superpowers/prds/PRD_<task>.md`, and `pla-build` generates it from the task's design, its plan and the rules of the memory (`config.fantastics`). It can only do that if the design and the plan follow this template; `pla-build` stops with an error when a heading is missing.

## The task

- The task is the branch without `feat/`: branch `feat/prd-per-task`, task `prd-per-task` (kebab-case).
- The design is `agents/superpowers/specs/<date>-<task>-design.md`; the plan is `agents/superpowers/plans/<date>-<task>.md`.
- Both carry the line `**Task:** <task>` near the top. Only plans with that line get a PRD.

## The design (superpowers:brainstorming)

These headings, each with its text, after the `**Task:**` line; other headings may follow:

- `## Context and why`: what the task is, for whom and why now.
- `## Goals`, `## Non-goals`, `## Anti-goals` (what would make it a failure even if it works).
- `## Decisions (do not ask)`: everything the user already decided; the agent never asks about these again.
- `## Constraints`: limits from the repo or the user.
- `## Approaches`: the ways considered, what each trades off, the one chosen and why.

## The plan (superpowers:writing-plans)

The Superpowers header, the `**Task:** <task>` line, and an optional `**Preferential:** <id>, <id>` line naming the preferential fantastics (ids of `config.fantastics`) that also apply; every obligatory fantastic is always in the PRD. Then these headings:

- `## Global Constraints`
- `## Tasks`, with the `### Task N:` sections under it.
- `## Acceptance Criteria`: checks a machine or a reader can confirm.
- `## When Blocked`: what to do instead of asking.
- `## Delivery`: commits, reviews and how the branch is finished.

## The PRD

Run `cargo run --release --bin pla-build`: it writes the PRD, and `pla-build --check` fails whenever the design or the plan changed after it. Never edit the PRD by hand. `pla-lint` fails on a `feat/<task>` branch whose task has no plan, design or PRD.

The PRD is an alternative way of working: if the flow of design + plan with subagents fails, only the PRD is handed to an agent, and it must be able to complete the task without asking.
