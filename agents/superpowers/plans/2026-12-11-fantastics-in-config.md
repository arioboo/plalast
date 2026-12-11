# The fantastics in config: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. In this repo the implementer is `plalast-implementer` and the reviewer `plalast-reviewer`.

**Goal:** every proven rule lives once, in `config.fantastics`, with its atoms in `config.atoms`; the rest of the memory only refers to them by id, and the repo behaves exactly as before.

**Architecture:** approach B of the spec. The data moves; only the loading layer changes (`fantastic::get`/`all`/`rules`, `formal::read_atoms`/`read_clauses`/`discharged`, `build.rs::formula_line` and the AGENTS.md list blocks, the lint resolvers), and it hands the rest of the code the same `Fantastic`, `Rule`, `Clause`, `Discharged` and `Atoms` as today.

**Tech Stack:** Rust (serde_json), the repo tools `pla-build`, `pla-lint`, `pla-verify`; Lean output unchanged.

**Spec:** `agents/superpowers/specs/2026-12-11-fantastics-in-config-design.md`

**Estimated time:** about 210 min (3 h 30 min): task 1 30 min, task 2 30 min, task 3 90 min, task 4 40 min, final review 20 min.

## Global Constraints

- Work in the worktree `agents/workspace/worktrees/fantastics-config`, branch `feat/fantastics-config`; build with `CARGO_TARGET_DIR` set to the main checkout's `target/` (`../../../../target` from the worktree).
- Every commit passes `cargo run --release --bin pla-verify` with 0 errors; each commit adds the `primary.changes` entry of the previous commit of the branch.
- Never edit a generated file; change `memory.json` (and `params.yaml` where authorized) and run `pla-build`.
- Never weaken a check: clause-fresh (text hash), non-vacuity, category and union consistency, Lean, the star ladder all keep working.
- No second copy of any rule, formula, hash or atom at any commit after its move.
- `params.yaml` may change only in: `config.obligatory: [static_rule, static_premise, dynamic_premise]` and `config.preferential: [good_practice, preference]`.
- Generated AGENTS.md and `agents/lean/Plalast/Clauses.lean` stay byte-identical except where a text names the new paths (the glossary).
- One-off migration scripts live in `agents/workspace/` and are never committed (Rust-only).

## Ids (exact values)

| order | key | type |
|---|---|---|
| 101 | single-source | static_rule |
| 102 | write-only-inside-the-root | static_rule |
| 103 | params-untouchable-memory-updatable | static_rule |
| 104 | secrets | static_rule |
| 201 | only-one-brain | static_premise |
| 202 | only-migrate-up | static_premise |
| 203 | one-folder-for-every-assistant | static_premise |
| 204 | specific-formats | static_premise |
| 205 | no-duplication | static_premise |
| 206 | open-source | static_premise |
| 207 | pareto-rule | static_premise |
| 208 | conservative-in-small-verified-steps | static_premise |
| 209 | lean-memory | static_premise |
| 301 | master-architecture | dynamic_premise |
| 302 | superpowers-workflow | dynamic_premise |
| 303 | memory-level | dynamic_premise |
| 304 | write-order | dynamic_premise |
| 305 | all-to-all-compatible | dynamic_premise |
| 306 | problem-first | dynamic_premise |
| 307 | better-deterministic-and-explained-than-interpreted | dynamic_premise |
| 308 | rust-only | dynamic_premise |
| 309 | pure-calculator | dynamic_premise |
| 310 | verification-precarious-growing | dynamic_premise |
| 401 | interruptor | good_practice |
| 402 | changes | good_practice |
| 403 | log | good_practice |
| 404 | zettelkasten-markdown-spirit | good_practice |
| 405 | where-things-go | good_practice |
| 501 | formal-verification | preference |
| 502 | languages | preference |

Type to category key (the loader's map): `static_rule`→`static_rules`, `static_premise`→`static_premises`, `dynamic_premise`→`dynamic_premises`, `good_practice`→`good_practices`, `preference`→`preferences`.

## Review Focus

1. A child of `config.fantastics` with an unknown `type`, a duplicated `order`, an `order` outside its type's hundred, or a key that is not kebab-case: `pla-lint memory` reports it with the path `config.fantastics.<key>`.
2. An explanation edited without touching its proposition: the clause-fresh check still fires (`[clause-stale]`, path `config.fantastics.<key>`).
3. A `proposition` of `union` on anything but a rule the union check discharges, or an atom named `union`: lint error.
4. A `solved_by` that names a display name, an unknown id, or a removed `primary.agents-md.<category>` path: lint error, not silence.
5. A section of AGENTS.md whose fantastics block names a type listed in neither `config.obligatory` nor `config.preferential`: lint error, and no `(obligatory)`/`(preferential)` mark.

---

### Task 1: atoms to `config.atoms`

**Files:**
- Modify: `memory.json` (move `primary.agents-md.atoms` → `config.atoms`, and `atom_groups` → `config.atom_groups` if present), `src/formal.rs` (`ATOMS_PATH`, `GROUPS_PATH`, `read_atoms`, fixtures), `src/bin/lint.rs` (the `atoms | atom_groups` exclusion), `tests/*.rs` fixtures.

**Interfaces:**
- Produces: `formal::read_atoms(cfg)` reading `config.atoms` / `config.atom_groups`, same `Atoms` result; error messages start with `config.atoms`.

- [ ] Step 1: change the fixture test `load_atoms_reads_fixture` to build `{"config": {"atoms": [...], "atom_groups": [["a","c"]]}}` and assert the same `Atoms`; run `cargo test load_atoms` → FAIL.
- [ ] Step 2: set `ATOMS_PATH = "config.atoms"`, `GROUPS_PATH = "config.atom_groups"`, read them from `cfg["config"]`; move the data in `memory.json`; update every other fixture that puts atoms under `primary.agents-md`.
- [ ] Step 3: `cargo test` → PASS; `pla-build`; `pla-verify` → 0 errors, 30 at 5.
- [ ] Step 4: commit `refactor(formal): atoms live in config.atoms`.

### Task 2: the fantastics loader (not yet wired)

**Files:**
- Modify: `src/fantastic.rs`.
- Test: unit tests in `src/fantastic.rs`.

**Interfaces:**
- Produces: `pub struct Entry<'a> { pub id: &'a str, pub order: u64, pub kind: &'a str /* type */, pub proposition: &'a str, pub explanation: &'a str, pub notes: &'a str, pub text_hash: &'a str }`; `pub fn entries(cfg: &Value) -> Vec<Entry<'_>>` (sorted by `order`); `pub const TYPES: [(&str, &str); 5]` (type, category key); `pub fn category_of(kind: &str) -> Option<&'static str>`; `pub fn entry_errors(cfg: &Value) -> Vec<String>` (Review Focus 1 and 3).

- [ ] Step 1: tests `entries_are_sorted_by_order`, `entry_errors_find_bad_type_order_key_and_union` with a three-entry fixture under `config.fantastics`; run → FAIL.
- [ ] Step 2: implement; `cargo test fantastic` → PASS; `pla-verify` green (nothing reads it yet).
- [ ] Step 3: commit `feat(fantastic): loader for config.fantastics`.

### Task 3: rules to `config.fantastics` and the readers switched

**Files:**
- Modify: `memory.json` (build `config.fantastics` from `<category>.items` + `<category>.formal` with the Ids table; delete those `items` and `formal`; `primary.problems.*.solved_by` → ids; AGENTS.md list blocks → `{"type": "fantastics", "fantastic_type": "<type>"}` in place of the `items` list, sibling blocks untouched), `params.yaml` (the two authorized lines), `src/fantastic.rs` (`get`, `kind_of`, `section_mark`, `unknown_kinds`, `path_of` callers), `src/formal.rs` (`read_clauses`, `discharged`, `current_hash`, error paths `config.fantastics.<id>`), `src/bin/build.rs` (`formula_line`, render of the `fantastics` block), `src/bin/lint.rs` (`solved_by` resolver by id; non-rule `primary.agents-md.*` paths still accepted), `src/lib.rs` (schema list at :373 if it names rules), every fixture in `src/` and `tests/` that builds rules under `primary.agents-md`.

**Interfaces:**
- Consumes: `entries`, `category_of`, `TYPES`, `entry_errors` (task 2); `read_atoms` (task 1).
- Produces: `fantastic::get(cfg, key)` returns the same `Fantastic` as before, built from `entries`; `Rule.name` stays the display name from `explanation`; `proposition == "union"` gives a `Discharged`.

- [ ] Step 1: run `pla-verify` and save its output and `agents/AGENTS.md`, `agents/lean/Plalast/Clauses.lean` as the baseline in `agents/workspace/`.
- [ ] Step 2: add tests `solved_by_names_ids` and `fantastics_block_renders_formula_lines` (a fixture with one static_rule renders `- Text…\n  Formula: \`…\``); add the Review Focus 2, 4 and 5 tests in `src/bin/lint.rs` / `src/fantastic.rs`; run → FAIL.
- [ ] Step 3: switch the readers listed above; migrate `memory.json` with a one-off script in `agents/workspace/`; change the two `params.yaml` lines; update fixtures and messages that name the old paths.
- [ ] Step 4: `pla-build`; `diff` the baseline AGENTS.md and Clauses.lean against the new ones → only the glossary line differs (or nothing); `grep -n '"formal"\|"items"' memory.json` shows no category of `primary.agents-md` with rules.
- [ ] Step 5: `pla-verify` → 0 errors, "30 rules: 30 at 5; Lean: passed".
- [ ] Step 6: commit `refactor(memory): the fantastics live in config.fantastics`.

### Task 4: notes, descriptions and references

**Files:**
- Modify: `memory.json` only (then `pla-build`).

- [ ] Step 1: write `notes` for the 30 entries: one or two sentences each on what enforces or checks the rule (hook, lint, test, `pla-verify` level) and its caveats; never the problems it solves or its stars.
- [ ] Step 2: rewrite `config.descr_+` / `config.descr_-` to include the fantastics and the atoms (and drop "not text for the docs" for them); fix `primary.descr_+`/`descr_-`, `primary.schema` entries, the glossary sentence ("generated from its clause in `config.fantastics` … each atom described in `config.atoms`") and any other text that names `primary.agents-md.<category>.formal` or `.atoms` (`grep -n 'agents-md\.\(atoms\|[a-z_]*\.formal\)' memory.json` → nothing).
- [ ] Step 3: `pla-build`; `pla-verify` → 0 errors, 30 at 5.
- [ ] Step 4: commit `docs(memory): notes of every fantastic; config describes them`.

### Final

- [ ] Whole-branch review by `plalast-reviewer`; fixes back to `plalast-implementer`; then superpowers:finishing-a-development-branch.
