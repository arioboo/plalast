# The fantastics in config: design

Date: 2026-12-11. Status: draft, waiting for the user's approval.

## Intent

Everything the memory says about the formal rules that are already proven (all 30 at 5 stars) moves to one level of `config`, `config.fantastics`, from which every rule hangs with the same shape. The rest of the memory keeps no copy and only refers to them by id. "Rule" is only one of the types, so the level is not called rules.

## Goals

- One child per fantastic under `config.fantastics`, each with a semantic id and an ordinal id, and the fields `type`, `proposition`, `explanation` and `notes`, all populated.
- The atoms move to `config.atoms`, one shared list every proposition uses.
- After the migration no rule text, formula, hash or atom stays anywhere else in `memory.json`; whatever named a rule (such as `primary.problems.*.solved_by`) names its semantic id.
- The generated docs (AGENTS.md first) read as today, and `pla-verify` gives the same result: 30 rules at 5 stars, Lean passed.

## Non-goals

- No rule changes its meaning, text or formula.
- The non-rule text of AGENTS.md (intro, glossary, `brain_keys_intro`, the state, map, commands and tools blocks of `dynamic_premises`) stays in `primary.agents-md`: it is doc text, not a fantastic.
- No new checks beyond what the new shape needs.

## Anti-goals

- A second copy of any rule, even during the migration (Only one brain, No duplication).
- Weakening any check to make the migration pass: the clause-fresh check (text hash), union and category consistency, non-vacuity and Lean all keep working.

## Constraints

- Only migrate UP!: `primary` to `config` is up, allowed. `config.descr_+` and `config.descr_-` are rewritten so they include the fantastics and the atoms; today `descr_-` excludes "text for the docs".
- Params untouchable: `config.obligatory` and `config.preferential` in `params.yaml` list `primary.agents-md.<category>` paths. They become lists of types. That change needs the user's explicit authorization.
- Generated files are only rebuilt with `pla-build`, never edited.

## Approaches

- A. Migrate the data and rewrite every reader (73 references in `formal.rs`, `fantastic.rs`, `lib.rs`, `build.rs` and `lint.rs`) to the new paths. Cleanest code, largest change, highest risk; about 4-5 h.
- **B (chosen by the user).** Migrate the data and change only the loading layer: the few readers that take rules, clauses and atoms out of the memory (`fantastic::get`/`all`/`rules`, `formal::read_atoms`/`read_clauses`/`discharged`, `build.rs::formula_line` and the AGENTS.md list blocks, lint's rule-name lookup) read `config.fantastics` and `config.atoms`, and give the rest of the code the same structures as today. Same clean memory, much smaller code change, today's tests prove the behaviour did not change; about 3-3.5 h.
- Keeping both shapes during a transition: rejected, it is a second copy.

## Shape

```json
"config": {
  "fantastics": {
    "single-source": {
      "order": 101,
      "type": "static_rule",
      "proposition": "!generated_file_hand_edited & ((memory_changed | params_changed) -> build_run)",
      "explanation": "Single source: a generated file is never edited by hand; ...",
      "notes": "...",
      "text_hash": "..."
    }
  },
  "atoms": [ {"name": "build_run", "descr_+": "...", "descr_-": "..."} ]
}
```

- **Semantic id**: the key, kebab-case from the rule name (`single-source`, `only-migrate-up`, `all-to-all-compatible`).
- **Ordinal id**: `order`, by type with gaps of 100: `static_rule` 101-199, `static_premise` 201-299, `dynamic_premise` 301-399, `good_practice` 401-499, `preference` 501-599, in today's order. The children are written in `order`.
- **type**: one of the five above, the sections of AGENTS.md in singular.
- **proposition**: the formula as today. "All-to-all compatible", which has none of its own, holds the reserved word `union` (and no atom may be named `union`).
- **explanation**: the rule text as AGENTS.md shows it, unchanged, name first (the display name stays the text up to the first `:` or `. `).
- **notes**: short human remarks the repo does not already say: what enforces or checks the rule (a hook, a lint, a test) and its caveats. Never the problems it solves (those stay in `primary.problems.*.solved_by`, now by id) nor anything computed (stars).
- **text_hash**: kept, because the clause-fresh check needs it; removing it would weaken a check.

## Rendering and params

- The AGENTS.md sections list a type instead of a path: a list block `{"type": "fantastics", "fantastic_type": "static_rule"}` renders each explanation with its `Formula:` line, in `order`.
- `config.obligatory: [static_rule, static_premise, dynamic_premise]`, `config.preferential: [good_practice, preference]`; the section title mark `(obligatory)` / `(preferential)` comes from the type of the section's fantastics block.

## Decided by the user

- Level `config.fantastics`; atoms in `config.atoms`; no `mark` field; approach B.
- The `params.yaml` change is authorized: `config.obligatory: [static_rule, static_premise, dynamic_premise]` and `config.preferential: [good_practice, preference]`.

## Answers to the builder check

- **Atoms, groups and param bindings** all move: `config.atoms` keeps each atom's optional `param` binding as today, and `primary.agents-md.atom_groups` (if present) becomes `config.atom_groups`. No atom data stays in `primary`.
- **`solved_by`** names semantic ids, a clean cut (no old display names). Ids are kebab-case without dots, so they never look like memory paths; the path of a non-rule block (such as `primary.agents-md.glossary`) is still accepted as today.
- **`dynamic_premises` section**: the fantastics block replaces the `items` list in place; the intro, state, map, modes, commands and tools blocks stay where they are, in `primary.agents-md`.
- **Lean**: the generated `Clauses.lean` keeps today's names (category key and display name), so it does not change; the loader gives the formal code the same category keys as today.
- **Other readers** (`pla-recall`, `primary.schema`, `config.structure`, tests): the builder greps every `agents-md` reference and moves each that names rules, clauses or atoms. Tests that fix `(category, display name)` pairs stay valid, since the loader keeps those structures. Estimate grows to about 3-3.5 h.

## Calls made by the designer (to check)

- `order` and `text_hash` are machine fields beside the four named ones.
- `union` as the reserved proposition of All-to-all compatible.
- What goes in `notes`, as above.

## Left to the builder

The exact Rust names, error messages, and the order of the migration steps, as long as every commit passes `pla-verify`.
