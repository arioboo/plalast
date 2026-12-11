# Superpowers integration: design

Date: 2026-12-11. Status: approved by the user.

## Intent

The user installed the Superpowers plugin (v7.0.2) and wants plalast to work the way Superpowers does, consistently, so the plugin and the rules of the repo never say different things.

## Decisions of the user

- Git and subagents: Superpowers wins (a worktree per plan, an implementer that commits, a reviewer per task, a final whole-branch review, `finishing-a-development-branch`).
- Verification and the rules of the repo: plalast wins (`pla-verify`, Single source, One folder, Changes, Conservative).
- The formal rules already declared change as little as possible; new verified rules may be added.
- Approach A: the Superpowers process with plalast's own subagents in its roles.
- Params: only `config.subagent_cycle` changes, to `implementer-reviewer` (authorized by the user).
- Worktrees: `agents/workspace/worktrees/<branch>`, made with `git worktree add` from `develop` (the native worktree tool writes under `.claude/`, which holds only links).

## Approaches considered

- A (chosen): Superpowers process, plalast subagents as implementer and reviewer. The subagents carry the rules of the repo, so verification stays plalast's.
- B: pure Superpowers with its generic subagents. Fewer files, but reviewers would not know what to check here; against "verification: plalast wins".
- Keeping writer-verifier-debug and using Superpowers only to design: against "subagents: Superpowers wins".

## Mapping

| Superpowers | plalast |
|---|---|
| implementer | `plalast-implementer` (was writer, absorbs debug); commits on the work branch, never pushes or merges |
| task reviewer and final review | `plalast-reviewer` (was verifier): spec and quality verdicts, `pla-verify`, `pla-audit`; read-only |
| on demand | `plalast-researcher`, unchanged |
| `docs/superpowers/specs/`, `docs/superpowers/plans/` | `agents/superpowers/specs/`, `agents/superpowers/plans/` (hand-written, committed) |
| `.superpowers/sdd/` | `.superpowers` is a link built by `pla-build` to `agents/workspace` (git-ignored), so the scratch lands in `agents/workspace/sdd/` |
| verification-before-completion | the evidence is the output of `pla-verify` |
| templates `Subagent (general-purpose)` | dispatched as `plalast-implementer` and `plalast-reviewer` |

## Rule changes

1. Master architecture: only its git part and the description of the cycle change; the formula tail `(master_arch & main_uses_git -> user_asked_git) & !subagent_uses_git` becomes `(subagent_uses_git -> subagent_commits_only)`. Push, merge and pull requests stay under Conservative.
2. New dynamic premise "Superpowers workflow": `(implementation_started -> design_approved & plan_written) & (task_done -> task_reviewed) & (work_claimed_done -> verify_run)`.

## Left to the builder

Wording of the texts, atom descriptions, and the descriptions of the new paths.
