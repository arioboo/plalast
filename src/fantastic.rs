//! The 4 fantásticos: the categories of AGENTS.md (static rules, static premises, dynamic
//! premises, good practices, preferences; there are more than four, the name stays), handled
//! one by one.
//!
//! Each category is a [`Fantastic`]: its key, its type in `config.fantastics` (such as
//! `static_rule`), its kind (`obligatory` or `preferential`, from `config.obligatory` /
//! `config.preferential`, which list types) and its rules, each with an id, a name and a text.
//!
//! [`CHECKS`] is the battery every category goes through: a check takes the brain and one
//! category and returns its failures. A check added to the table runs on every category, in the
//! lint (`pla-lint memory`) and in `tests/fantastic.rs`.

use crate::{arr, config, problems, strings};
use serde_json::Value;

/// The categories of AGENTS.md, in their order, as keys of `primary.agents-md`.
pub const CATEGORIES: [&str; 5] = [
    "static_rules",
    "static_premises",
    "dynamic_premises",
    "good_practices",
    "preferences",
];

/// The kinds a category can have, as the params that list them (`config.<kind>`).
pub const KINDS: [&str; 2] = ["obligatory", "preferential"];

/// The types of `config.fantastics`, each with the category key of AGENTS.md it renders in, in
/// order; the ordinal ids of type `i` (from 0) are `100 * (i + 1) + 1` to `100 * (i + 1) + 99`.
pub const TYPES: [(&str, &str); 5] = [
    ("static_rule", "static_rules"),
    ("static_premise", "static_premises"),
    ("dynamic_premise", "dynamic_premises"),
    ("good_practice", "good_practices"),
    ("preference", "preferences"),
];

/// Fields a child of `config.fantastics` may have.
const ENTRY_FIELDS: [&str; 6] = [
    "order",
    "type",
    "proposition",
    "explanation",
    "notes",
    "text_hash",
];

/// The proposition of a fantastic that the union check discharges (it has no formula of its own).
pub const UNION: &str = "union";

/// The generated line under a fantastic (in AGENTS.md and in a PRD): its proposition, never
/// copied into the text; [`UNION`] says it has no formula of its own.
#[must_use]
pub fn formula_line(proposition: &str) -> String {
    if proposition == UNION {
        "\n  Formula: none of its own; it holds when all clauses together are consistent (union check).".to_string()
    } else {
        format!("\n  Formula: `{proposition}`")
    }
}

/// The category key of a type, such as `static_rules` for `static_rule`.
#[must_use]
pub fn category_of(kind: &str) -> Option<&'static str> {
    TYPES.iter().find(|(t, _)| *t == kind).map(|(_, c)| *c)
}

/// The type of a category key, such as `static_rule` for `static_rules`.
#[must_use]
pub fn type_of(category: &str) -> Option<&'static str> {
    TYPES.iter().find(|(_, c)| *c == category).map(|(t, _)| *t)
}

/// One child of `config.fantastics`: its semantic id (the key), its ordinal id and its fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub id: &'a str,
    pub order: u64,
    /// The `type` field, such as `static_rule`.
    pub kind: &'a str,
    pub proposition: &'a str,
    pub explanation: &'a str,
    pub notes: &'a str,
    pub text_hash: &'a str,
}

/// Every child of `config.fantastics`, sorted by `order`; a missing field reads as empty (or 0),
/// [`entry_errors`] reports it.
#[must_use]
pub fn entries(cfg: &Value) -> Vec<Entry<'_>> {
    let Some(map) = config(cfg).get("fantastics").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out: Vec<Entry<'_>> = map
        .iter()
        .map(|(id, v)| Entry {
            id,
            order: v.get("order").and_then(Value::as_u64).unwrap_or(0),
            kind: field(v, "type"),
            proposition: field(v, "proposition"),
            explanation: field(v, "explanation"),
            notes: field(v, "notes"),
            text_hash: field(v, "text_hash"),
        })
        .collect();
    out.sort_by_key(|e| e.order);
    out
}

fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn is_kebab(id: &str) -> bool {
    !id.is_empty()
        && id.split('-').all(|w| {
            !w.is_empty()
                && w.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// Every malformed child of `config.fantastics`, each message starting with its path: a key that
/// is not kebab-case, an unknown field, an unknown type, an `order` repeated or outside its
/// type's hundred, an empty proposition or explanation, `notes` not a string, a `text_hash` that
/// is not 16 lowercase hex digits; and an atom named `union`, the reserved proposition.
#[must_use]
pub fn entry_errors(cfg: &Value) -> Vec<String> {
    let mut errs = Vec::new();
    let Some(f) = config(cfg).get("fantastics") else {
        return errs;
    };
    let Some(map) = f.as_object() else {
        return vec!["config.fantastics: must be an object of id to fantastic".to_string()];
    };
    let mut seen: Vec<(u64, &str)> = Vec::new();
    for (id, v) in map {
        let at = format!("config.fantastics.{id}");
        if !is_kebab(id) {
            errs.push(format!(
                "{at}: the id `{id}` must be kebab-case (such as `single-source`)"
            ));
        }
        let Some(obj) = v.as_object() else {
            errs.push(format!("{at}: must be an object"));
            continue;
        };
        for k in obj.keys().filter(|k| !ENTRY_FIELDS.contains(&k.as_str())) {
            errs.push(format!(
                "{at}: unknown field `{k}` (allowed: {})",
                ENTRY_FIELDS.join(", ")
            ));
        }
        let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
        let index = TYPES.iter().position(|(t, _)| *t == kind);
        if index.is_none() {
            let names: Vec<&str> = TYPES.iter().map(|(t, _)| *t).collect();
            errs.push(format!("{at}: `type` must be one of {}", names.join(", ")));
        }
        match v.get("order").and_then(Value::as_u64) {
            None => errs.push(format!("{at}: `order` must be a whole number")),
            Some(o) => {
                if let Some(i) = index {
                    let base = 100 * (i as u64 + 1);
                    if o <= base || o >= base + 100 {
                        errs.push(format!(
                            "{at}: `order` {o} is outside the ids of `{kind}` ({}-{})",
                            base + 1,
                            base + 99
                        ));
                    }
                }
                if let Some((_, other)) = seen.iter().find(|(n, _)| *n == o) {
                    errs.push(format!("{at}: `order` {o} is also the order of `{other}`"));
                }
                seen.push((o, id));
            }
        }
        for k in ["proposition", "explanation"] {
            if v.get(k)
                .and_then(Value::as_str)
                .is_none_or(|t| t.trim().is_empty())
            {
                errs.push(format!("{at}: `{k}` must be a non-empty string"));
            }
        }
        if !v.get("notes").is_some_and(Value::is_string) {
            errs.push(format!("{at}: `notes` must be a string"));
        }
        let hash = v.get("text_hash").and_then(Value::as_str).unwrap_or("");
        if hash.len() != 16 || !hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) {
            errs.push(format!(
                "{at}: `text_hash` must be exactly 16 lowercase hex digits"
            ));
        }
    }
    if arr(config(cfg), "atoms").iter().any(|a| a["name"] == UNION) {
        errs.push(format!("config.atoms: no atom may be named `{UNION}`, the reserved proposition of a fantastic the union check discharges"));
    }
    errs
}

/// One rule of a category: its name (its text up to the first `:` or `. `) and its full text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule<'a> {
    /// Its semantic id, the key of `config.fantastics` (such as `single-source`).
    pub id: &'a str,
    pub name: &'a str,
    pub text: &'a str,
}

/// One category of AGENTS.md with its rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fantastic<'a> {
    /// Key of the category, such as `static_rules`.
    pub key: &'static str,
    /// Its type in `config.fantastics`, such as `static_rule`.
    pub path: String,
    /// `obligatory` or `preferential`; None when no param lists it.
    pub kind: Option<&'static str>,
    pub rules: Vec<Rule<'a>>,
}

/// Name of a rule: its text up to the first `:` or `. ` (such as `Pareto rule`).
#[must_use]
pub fn rule_name(text: &str) -> &str {
    let end = [text.find(':'), text.find(". ")]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(text.len());
    text[..end].trim_end_matches('.').trim()
}

/// The type of a category as `config.obligatory` and `config.preferential` list it (such as
/// `static_rule` for `static_rules`); the key itself when it is no category.
#[must_use]
pub fn path_of(key: &str) -> String {
    type_of(key).unwrap_or(key).to_string()
}

/// The kind of the category of type `path`: the first of [`KINDS`] whose param lists it.
#[must_use]
pub fn kind_of(cfg: &Value, path: &str) -> Option<&'static str> {
    KINDS
        .into_iter()
        .find(|k| strings(config(cfg), k).iter().any(|p| p == path))
}

/// One category, by key, with its rules.
#[must_use]
pub fn get<'a>(cfg: &'a Value, key: &'static str) -> Fantastic<'a> {
    let path = path_of(key);
    let rules = entries(cfg)
        .into_iter()
        .filter(|e| e.kind == path)
        .map(|e| Rule {
            id: e.id,
            name: rule_name(e.explanation),
            text: e.explanation,
        })
        .collect();
    Fantastic {
        key,
        kind: kind_of(cfg, &path),
        path,
        rules,
    }
}

/// Every category, in order.
#[must_use]
pub fn all(cfg: &Value) -> Vec<Fantastic<'_>> {
    CATEGORIES.into_iter().map(|k| get(cfg, k)).collect()
}

/// Every rule of every category as `(category key, rule name)`, in order.
#[must_use]
pub fn rules(cfg: &Value) -> Vec<(&'static str, &str)> {
    all(cfg)
        .into_iter()
        .flat_map(|f| f.rules.into_iter().map(move |r| (f.key, r.name)))
        .collect()
}

/// ` (obligatory)` or ` (preferential)` for a doc section with a `fantastics` block whose
/// `fantastic_type` is listed in that param; empty otherwise. AGENTS.md titles use it.
#[must_use]
pub fn section_mark(cfg: &Value, section: &Value) -> String {
    for kind in KINDS {
        let listed = strings(config(cfg), kind);
        let hit = arr(section, "blocks")
            .iter()
            .filter(|b| b["type"] == "fantastics")
            .filter_map(|b| b["fantastic_type"].as_str())
            .any(|t| listed.iter().any(|p| p == t));
        if hit {
            return format!(" ({kind})");
        }
    }
    String::new()
}

/// Entries of `config.obligatory` or `config.preferential` that are not a type of
/// `config.fantastics`.
#[must_use]
pub fn unknown_kinds(cfg: &Value) -> Vec<(&'static str, String)> {
    let known: Vec<String> = CATEGORIES.iter().map(|k| path_of(k)).collect();
    KINDS
        .into_iter()
        .flat_map(|kind| {
            strings(config(cfg), kind)
                .into_iter()
                .filter(|p| !known.contains(p))
                .map(move |p| (kind, p))
        })
        .collect()
}

// ---------- the battery ----------

/// A check of one category: its failures, as messages (empty when it passes).
pub type Check = fn(&Value, &Fantastic) -> Vec<String>;

/// The battery of checks every category goes through, by name: the four about the text of its
/// rules (one kind, unique names, solves a problem, rendered); on its formal clauses
/// (`crate::formal`), that they are well formed, that none is a tautology or unsatisfiable
/// alone, that they hold together in every allowed config of the params, that every rule has a
/// clause or a union mark (a new rule must come with its clause in the same change) and that
/// none is stale; and that every reference in a rule text (`(see X)`, backticked memory paths
/// and file paths) points at something that exists. Add a check here and every category runs it
/// (in `pla-lint memory` and in `tests/fantastic.rs`).
pub const CHECKS: [(&str, Check); 10] = [
    ("one-kind", one_kind),
    ("unique-names", unique_names),
    ("solves-a-problem", solves_a_problem),
    ("rendered", rendered),
    ("clause-wellformed", clause_wellformed),
    ("clause-non-vacuous", clause_non_vacuous),
    ("category-consistent", category_consistent),
    ("formal-covered", formal_covered),
    ("clause-fresh", clause_fresh),
    ("references", references),
];

fn formal_covered(cfg: &Value, f: &Fantastic) -> Vec<String> {
    crate::formal::uncovered(cfg, f.key)
}

fn clause_fresh(cfg: &Value, f: &Fantastic) -> Vec<String> {
    crate::formal::stale(cfg, f.key)
}

/// Extensions that make a backticked token a file name, not a field of the memory (`data.json`).
const FILE_EXTENSIONS: [&str; 10] = [
    "md", "json", "yaml", "yml", "rs", "toml", "sh", "pdf", "lean", "txt",
];

/// Whether a token that starts like a path of the memory is one, in this order: it resolves (or
/// is a param switch); or a prefix of it resolves to an object with a key equal to the rest,
/// dots included (`primary.structure.memory.json`); or it has one dot and a known file extension
/// (`data.json`).
fn is_memory_reference(cfg: &Value, tok: &str) -> bool {
    if crate::lookup(cfg, tok).is_some() || crate::interruptor(cfg, tok).is_some() {
        return true;
    }
    let dots: Vec<usize> = tok.match_indices('.').map(|(i, _)| i).collect();
    if dots
        .iter()
        .any(|&i| crate::lookup(cfg, &tok[..i]).is_some_and(|v| v.get(&tok[i + 1..]).is_some()))
    {
        return true;
    }
    dots.len() == 1 && FILE_EXTENSIONS.contains(&&tok[dots[0] + 1..])
}

/// Whether `tok` is a path of `config.structure`, or lies under a listed folder and exists on
/// disk relative to the repo root (the memory alone does not list every file of a folder).
fn is_listed_path(cfg: &Value, tok: &str) -> bool {
    let paths: Vec<String> = crate::structure(cfg)
        .iter()
        .filter_map(|e| crate::entry_path(cfg, e))
        .collect();
    paths.iter().any(|p| p == tok)
        || (paths
            .iter()
            .any(|p| p.ends_with('/') && (tok.starts_with(p.as_str()) || format!("{tok}/") == *p))
            && crate::find_root().is_ok_and(|root| root.join(tok).exists()))
}

/// The backticked tokens of a text without `<` or a space.
fn plain_tokens(text: &str) -> Vec<&str> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .filter(|t| !t.contains('<') && !t.contains(' ') && !t.is_empty())
        .collect()
}

/// Every reference in the text of each rule points at something that exists: `(see X)` a rule,
/// a section title of AGENTS.md or a listed path; a backticked `config.`, `primary.` or `data.`
/// token a field of the memory or a param switch; a backticked token with `/` a path of
/// `config.structure` (or under a listed folder). A URL, an absolute path of the machine, a
/// fraction and a file name such as `data.json` are not references; text with an odd number of
/// backticks is an error.
fn references(cfg: &Value, f: &Fantastic) -> Vec<String> {
    let names: Vec<&str> = rules(cfg).into_iter().map(|(_, n)| n).collect();
    let titles: Vec<&str> = arr(&crate::content(cfg)["agents_md"], "sections")
        .iter()
        .filter_map(|s| s["title"].as_str())
        .collect();
    let mut out = Vec::new();
    for r in &f.rules {
        let mut rest = r.text;
        while let Some(i) = rest.find("(see ") {
            let after = &rest[i + 5..];
            let Some(j) = after.find(')') else { break };
            let x = &after[..j];
            rest = &after[j..];
            let listed = x
                .strip_prefix('`')
                .and_then(|t| t.split('`').next())
                .is_some_and(|t| is_listed_path(cfg, t));
            if !(names.contains(&x) || titles.contains(&x) || listed) {
                out.push(format!(
                    "`{}`: (see {x}) names no rule, AGENTS.md section or listed path",
                    r.name
                ));
            }
        }
        if r.text.matches('`').count() % 2 == 1 {
            out.push(format!(
                "`{}`: an odd number of backticks: a token is left open",
                r.name
            ));
            continue;
        }
        for tok in plain_tokens(r.text) {
            let digits_only = tok.chars().all(|c| c.is_ascii_digit() || c == '/');
            if tok.contains("://") || tok.starts_with('/') || digits_only {
                continue; // a URL, an absolute path of the machine, a fraction
            }
            if ["config.", "primary.", "data."]
                .iter()
                .any(|p| tok.starts_with(p))
            {
                if !is_memory_reference(cfg, tok) {
                    out.push(format!(
                        "`{}`: `{tok}` is not a field of the memory nor a param",
                        r.name
                    ));
                }
            } else if tok.contains('/') && !is_listed_path(cfg, tok) {
                out.push(format!(
                    "`{}`: `{tok}` is not a path of config.structure",
                    r.name
                ));
            }
        }
    }
    out
}

fn clause_wellformed(cfg: &Value, f: &Fantastic) -> Vec<String> {
    crate::formal::wellformed(cfg, f.key)
}

fn clause_non_vacuous(cfg: &Value, f: &Fantastic) -> Vec<String> {
    crate::formal::non_vacuous(cfg, f.key)
}

fn category_consistent(cfg: &Value, f: &Fantastic) -> Vec<String> {
    crate::formal::category_consistent(cfg, f.key)
}

/// Runs every check on every category: `(category key, check name, message)` per failure.
#[must_use]
pub fn check(cfg: &Value) -> Vec<(&'static str, &'static str, String)> {
    let mut out = Vec::new();
    for f in all(cfg) {
        for (name, run) in CHECKS {
            out.extend(run(cfg, &f).into_iter().map(|m| (f.key, name, m)));
        }
    }
    out
}

/// The category is listed exactly once, in `config.obligatory` or `config.preferential`.
fn one_kind(cfg: &Value, f: &Fantastic) -> Vec<String> {
    let times: usize = KINDS
        .iter()
        .map(|k| {
            strings(config(cfg), k)
                .iter()
                .filter(|p| **p == f.path)
                .count()
        })
        .sum();
    match times {
        1 => vec![],
        0 => vec![format!(
            "`{}` is neither in config.obligatory nor in config.preferential",
            f.path
        )],
        _ => vec![format!(
            "`{}` is listed {times} times in config.obligatory and config.preferential",
            f.path
        )],
    }
}

/// No rule name of the category is used by another rule, here or in another category (the
/// display name is the rule's handle in the docs and in the formal checks).
fn unique_names(cfg: &Value, f: &Fantastic) -> Vec<String> {
    let everyone = rules(cfg);
    f.rules
        .iter()
        .filter(|r| everyone.iter().filter(|(_, n)| *n == r.name).count() > 1)
        .map(|r| format!("rule name `{}` is used twice in config.fantastics; the checks could not tell them apart", r.name))
        .collect()
}

/// Whether the fantastic `id` is in the `solved_by` of some problem of `primary.problems`.
fn solves(cfg: &Value, id: &str) -> bool {
    problems(cfg)
        .into_iter()
        .any(|(_, p)| arr(p, "solved_by").iter().any(|v| v.as_str() == Some(id)))
}

/// Every rule of the category solves a problem of `primary.problems` (Lean memory).
fn solves_a_problem(cfg: &Value, f: &Fantastic) -> Vec<String> {
    f.rules
        .iter()
        .filter(|r| !solves(cfg, r.id))
        .map(|r| {
            format!(
                "`{}` solves no problem in primary.problems (Lean memory)",
                r.id
            )
        })
        .collect()
}

/// The category is shown in AGENTS.md: a section of `primary.docs.content.agents_md` has a
/// `fantastics` block of its type.
fn rendered(cfg: &Value, f: &Fantastic) -> Vec<String> {
    let shown = arr(&crate::content(cfg)["agents_md"], "sections")
        .iter()
        .flat_map(|s| arr(s, "blocks"))
        .any(|b| {
            b["type"] == "fantastics" && b["fantastic_type"].as_str() == Some(f.path.as_str())
        });
    if shown {
        vec![]
    } else {
        vec![format!(
            "no section of AGENTS.md has a fantastics block of type `{}`",
            f.path
        )]
    }
}

// ---------- the ladder of stars ----------

/// What `lake build` said, passed in by the caller (this library runs no program).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lean {
    /// The Lean project builds: the witnesses are certified.
    Passed,
    /// It did not build, or it is out of date; the reason.
    Failed(String),
    /// It could not run (no lake, no project); the reason.
    Skipped(String),
}

/// The stars of one rule (see [`stars`]) and what blocks the next one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stars<'a> {
    pub category: &'static str,
    pub rule: &'a str,
    /// 0 to 5.
    pub stars: u8,
    /// What blocks the next star; empty at 5.
    pub why: String,
    /// How the rule is formalized, if it is.
    pub formal: Formal,
}

/// How a rule is formalized: not at all (prose only), by a clause with a formula, or discharged
/// by the union check (a rule that is the consistency of all the clauses together).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formal {
    None,
    Clause,
    Union,
}

/// Whether the generated Lean `text` has the theorem that proves what the failure `msg` says: a
/// clause that is a tautology (`never false`) or unsatisfiable (`never true`), a contradiction
/// between rules in every config it lists, or that no config is allowed.
fn certified_by_lean(text: &str, scope: &str, rule: Option<&str>, msg: &str) -> bool {
    let has = |name: String| text.contains(&format!("theorem «{name}»"));
    if let (Some(r), true) = (rule, msg.contains("the clause is a tautology")) {
        return has(format!("{scope}/{r}/never false"));
    }
    if let (Some(r), true) = (rule, msg.contains("the clause is unsatisfiable by itself")) {
        return has(format!("{scope}/{r}/never true"));
    }
    if msg.starts_with("no config of the params satisfies") {
        return has("no allowed config".to_string());
    }
    let Some((names, rest)) = msg
        .strip_prefix("contradiction between ")
        .and_then(|m| m.split_once(" (configs: "))
    else {
        return false;
    };
    let names = names
        .trim_matches('`')
        .split("`, `")
        .collect::<Vec<_>>()
        .join(" & ");
    let configs = rest.split(')').next().unwrap_or("");
    configs
        .split("; ")
        .all(|at| has(format!("{scope}/contradiction {names} (config {at})")))
}

/// The ladder of stars of every rule, in order, computed from the brain every time and never
/// stored: 1 declared (a kind, a unique name, a problem solved, shown in AGENTS.md); 2
/// formalized (a clause that is loaded, not stale and not vacuous); 3 consistent in its category;
/// 4 consistent with all the clauses (union) and the atoms well declared; 5 certified by Lean.
/// A "not checked" answer of a consistency check counts as a failure. No star is given over a
/// missing one (`crate::verified::ladder`).
#[must_use]
pub fn stars<'a>(cfg: &'a Value, lean: &Lean) -> Vec<Stars<'a>> {
    use crate::formal;
    let atoms = formal::declared(cfg);
    let clauses = formal::read_clauses(cfg).0;
    let atom_errs = formal::atom_errors(cfg);
    let union = formal::union_consistent(cfg);
    let every_well_formed = CATEGORIES
        .iter()
        .all(|k| formal::wellformed(cfg, k).is_empty());
    let marks = formal::discharged(cfg);
    let union_lean = (!marks.is_empty() || *lean == Lean::Passed).then(|| formal::lean(cfg));
    let certified = |scope: &str, rule: Option<&str>, msg: &str| {
        *lean == Lean::Passed
            && union_lean
                .as_ref()
                .is_some_and(|t| certified_by_lean(t, scope, rule, msg))
    };
    let mut out = Vec::new();
    for f in all(cfg) {
        let wf = formal::wellformed(cfg, f.key);
        let cat = formal::category_consistent(cfg, f.key);
        let shown = rendered(cfg, &f);
        let kind = one_kind(cfg, &f);
        for r in &f.rules {
            let named = rules(cfg).iter().filter(|(_, n)| *n == r.name).count();
            let mut why = Vec::new();
            why.extend(kind.iter().cloned());
            why.extend(shown.iter().cloned());
            if named > 1 {
                why.push(format!("rule name `{}` is used twice", r.name));
            }
            if !solves(cfg, r.id) {
                why.push("it solves no problem in primary.problems".to_string());
            }
            let d = why.is_empty();
            let clause = clauses
                .iter()
                .find(|c| c.category == f.key && c.rule == r.name);
            let mark = marks
                .iter()
                .find(|m| m.category == f.key && m.rule == r.name);
            let mut fw = Vec::new();
            match (clause, mark) {
                (None, Some(m)) => {
                    if formal::is_stale_mark(cfg, m) {
                        fw.push("the mark is stale: the rule text changed".to_string());
                    }
                    if !formal::union_adds_something(&atoms, &clauses) {
                        fw.push("the union check is vacuous: no non-param atom is shared by two categories".to_string());
                    }
                }
                (None, None) => fw.push("no formal clause (prose only)".to_string()),
                (Some(c), _) => {
                    if formal::is_stale(cfg, c) {
                        fw.push("the clause is stale: the rule text changed".to_string());
                    }
                    fw.extend(formal::vacuity(&atoms, c));
                }
            }
            let fo = fw.is_empty();
            let mut cw = wf.clone();
            cw.extend(cat.iter().cloned());
            let mut uw = atom_errs.clone();
            uw.extend(union.iter().cloned());
            if !every_well_formed {
                uw.push("a clause of some category is malformed".to_string());
            }
            let (c3, u4) = (cw.is_empty(), uw.is_empty());
            let per_config_only = mark.is_some()
                && union_lean
                    .as_ref()
                    .is_some_and(|t| !t.contains("theorem «all/every allowed config»"));
            let l5 = *lean == Lean::Passed && !per_config_only;
            let n = crate::verified::ladder(d, fo, c3, u4, l5);
            let note = |v: Vec<String>, scope: &str, rule: Option<&str>| -> Vec<String> {
                v.into_iter()
                    .map(|m| {
                        if certified(scope, rule, &m) {
                            format!("{m} (certified by Lean)")
                        } else {
                            m
                        }
                    })
                    .collect()
            };
            let blocked = match n {
                0 => why,
                1 => note(fw, f.key, Some(r.name)),
                2 => note(cw, f.key, None),
                3 => note(uw, "all", None),
                4 => match lean {
                    Lean::Passed if per_config_only => {
                        vec!["the union is certified per config only".to_string()]
                    }
                    Lean::Passed => Vec::new(),
                    Lean::Failed(m) | Lean::Skipped(m) => vec![m.clone()],
                },
                _ => Vec::new(),
            };
            out.push(Stars {
                category: f.key,
                rule: r.name,
                stars: n,
                why: blocked.join("; "),
                formal: match (clause, mark) {
                    (Some(_), _) => Formal::Clause,
                    (None, Some(_)) => Formal::Union,
                    (None, None) => Formal::None,
                },
            });
        }
    }
    out
}

/// Test support: turns a fixture written in the old shape (`primary.agents-md.<category>` with
/// `items` and `formal`, `config.obligatory`/`config.preferential` as category paths, list
/// blocks with `ref` to the items, `solved_by` by rule name) into `config.fantastics` and the
/// rest of the new shape, keeping the old keys (the code no longer reads them). Ids are
/// `<type>-<name>` in kebab-case, orders follow the items. Call it again after mutating a fixture.
#[cfg(test)]
pub mod testing {
    use super::{arr, rule_name, TYPES};
    use serde_json::{json, Map, Value};

    fn slug(name: &str) -> String {
        let mut out = String::new();
        for c in name.to_lowercase().chars() {
            if c.is_ascii_alphanumeric() {
                out.push(c);
            } else if !out.ends_with('-') {
                out.push('-');
            }
        }
        out.trim_matches('-').to_string()
    }

    pub fn sync(cfg: &mut Value) {
        let mut fan = Map::new();
        let mut ids: Vec<(String, String)> = Vec::new();
        for (i, (kind, cat)) in TYPES.iter().enumerate() {
            let c = cfg["primary"]["agents-md"][*cat].clone();
            for (j, text) in arr(&c, "items")
                .iter()
                .filter_map(Value::as_str)
                .enumerate()
            {
                let name = rule_name(text);
                let id = format!("{}-{}", kind.replace('_', "-"), slug(name));
                let f = &c["formal"][name];
                let prop = match (f["formula"].as_str(), f["discharged_by"].as_str()) {
                    (Some(x), None) => x.to_string(),
                    (None, Some(d)) => d.to_string(),
                    _ => String::new(),
                };
                fan.insert(
                    id.clone(),
                    json!({"order": 100 * (i as u64 + 1) + j as u64 + 1, "type": kind,
                           "proposition": prop, "explanation": text, "notes": "",
                           "text_hash": f["text_hash"].as_str().unwrap_or("")}),
                );
                ids.push((name.to_string(), id));
            }
        }
        cfg["config"]["fantastics"] = Value::Object(fan);
        for k in ["obligatory", "preferential"] {
            if let Some(list) = cfg["config"][k].as_array_mut() {
                for v in list.iter_mut() {
                    if let Some(t) = v
                        .as_str()
                        .and_then(|p| p.strip_prefix("primary.agents-md."))
                        .and_then(super::type_of)
                    {
                        *v = json!(t);
                    }
                }
            }
        }
        if let Some(items) = cfg["primary"]["problems"]["items"].as_object_mut() {
            for p in items.values_mut() {
                if let Some(list) = p["solved_by"].as_array_mut() {
                    for v in list.iter_mut() {
                        if let Some((_, id)) =
                            ids.iter().find(|(n, _)| Some(n.as_str()) == v.as_str())
                        {
                            *v = json!(id);
                        }
                    }
                }
            }
        }
        if let Some(sections) =
            cfg["primary"]["docs"]["content"]["agents_md"]["sections"].as_array_mut()
        {
            for s in sections {
                if let Some(blocks) = s["blocks"].as_array_mut() {
                    for b in blocks {
                        let t = b["ref"]
                            .as_str()
                            .and_then(|r| r.strip_prefix("primary.agents-md."))
                            .and_then(|r| r.strip_suffix(".items"))
                            .and_then(super::type_of);
                        if let (Some(t), Some("list")) = (t, b["type"].as_str()) {
                            *b = json!({"type": "fantastics", "fantastic_type": t});
                        }
                    }
                }
            }
        }
    }

    /// The id `sync` gives the rule `name` of category `cat`.
    pub fn id(cat: &str, name: &str) -> String {
        format!(
            "{}-{}",
            super::type_of(cat).unwrap_or(cat).replace('_', "-"),
            slug(name)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // ---------- config.fantastics ----------

    fn fx(key: &str, order: u64, kind: &str, prop: &str) -> (String, Value) {
        (
            key.to_string(),
            json!({"order": order, "type": kind, "proposition": prop,
                   "explanation": format!("{key}: text."), "notes": "", "text_hash": "0123456789abcdef"}),
        )
    }

    fn fbrain(items: Vec<(String, Value)>) -> Value {
        let map: serde_json::Map<String, Value> = items.into_iter().collect();
        json!({"config": {"fantastics": map, "atoms": [{"name": "x", "descr_+": "a", "descr_-": "b"}]}})
    }

    #[test]
    fn entries_are_sorted_by_order() {
        let cfg = fbrain(vec![
            fx("beta", 201, "static_premise", "x"),
            fx("alpha", 101, "static_rule", "!x"),
            fx("gamma", 305, "dynamic_premise", "union"),
        ]);
        let e = entries(&cfg);
        let ids: Vec<(&str, u64, &str)> = e.iter().map(|e| (e.id, e.order, e.kind)).collect();
        assert_eq!(
            ids,
            [
                ("alpha", 101, "static_rule"),
                ("beta", 201, "static_premise"),
                ("gamma", 305, "dynamic_premise")
            ]
        );
        assert_eq!(e[0].proposition, "!x");
        assert_eq!(e[0].explanation, "alpha: text.");
        assert_eq!(e[0].text_hash, "0123456789abcdef");
        assert_eq!(category_of("good_practice"), Some("good_practices"));
        assert_eq!(category_of("rule"), None);
        assert!(entry_errors(&cfg).is_empty(), "{:?}", entry_errors(&cfg));
    }

    #[test]
    fn entry_errors_find_bad_type_order_key_and_union() {
        let err = |items: Vec<(String, Value)>| entry_errors(&fbrain(items)).join("\n");
        let e = err(vec![fx("alpha", 101, "rule", "x")]);
        assert!(
            e.contains("config.fantastics.alpha") && e.contains("type"),
            "{e}"
        );
        let e = err(vec![
            fx("alpha", 101, "static_rule", "x"),
            fx("beta", 101, "static_rule", "x"),
        ]);
        assert!(e.contains("101") && e.contains("beta"), "{e}");
        let e = err(vec![fx("alpha", 201, "static_rule", "x")]);
        assert!(
            e.contains("config.fantastics.alpha") && e.contains("201"),
            "{e}"
        );
        let e = err(vec![fx("Alpha_Rule", 101, "static_rule", "x")]);
        assert!(e.contains("Alpha_Rule") && e.contains("kebab"), "{e}");
        let mut extra = fx("alpha", 101, "static_rule", "x");
        extra.1["mark"] = json!("obligatory");
        assert!(err(vec![extra]).contains("mark"));
        let mut no_hash = fx("alpha", 101, "static_rule", "x");
        no_hash.1["text_hash"] = json!("nope");
        assert!(err(vec![no_hash]).contains("text_hash"));
        let mut cfg = fbrain(vec![fx("alpha", 101, "static_rule", "x")]);
        cfg["config"]["atoms"] = json!([{"name": "union", "descr_+": "a", "descr_-": "b"}]);
        assert!(entry_errors(&cfg).join("\n").contains("union"));
    }

    use serde_json::json;

    fn brain() -> Value {
        let mut c = json!({
            "config": {
                "obligatory": ["primary.agents-md.static_rules"],
                "preferential": ["primary.agents-md.preferences", "primary.agents-md.preferences"]
            },
            "primary": {
                "agents-md": {
                    "static_rules": {"items": ["Alpha: a.", "Beta. b"]},
                    "preferences": {"items": ["Alpha: again."]}
                },
                "problems": {"items": {"p": {"solved_by": ["Alpha"]}}},
                "docs": {"content": {"agents_md": {"sections": [
                    {"blocks": [{"type": "list", "ref": "primary.agents-md.static_rules.items"}]}
                ]}}}
            }
        });
        testing::sync(&mut c);
        c
    }

    #[test]
    fn categories_carry_their_path_kind_and_named_rules() {
        let c = brain();
        let f = get(&c, "static_rules");
        assert_eq!(f.path, "static_rule");
        assert_eq!(f.kind, Some("obligatory"));
        assert_eq!(
            f.rules.iter().map(|r| r.name).collect::<Vec<_>>(),
            ["Alpha", "Beta"]
        );
        assert_eq!(get(&c, "good_practices").kind, None);
        assert_eq!(all(&c).len(), CATEGORIES.len());
    }

    #[test]
    fn section_marks_follow_the_kind_of_the_category() {
        let c = brain();
        let s = |t: &str| json!({"blocks": [{"type": "fantastics", "fantastic_type": t}]});
        assert_eq!(section_mark(&c, &s("static_rule")), " (obligatory)");
        assert_eq!(section_mark(&c, &s("preference")), " (preferential)");
        assert_eq!(section_mark(&c, &s("static_rules")), "");
        let list = json!({"blocks": [{"type": "list", "ref": "static_rule"}]});
        assert_eq!(section_mark(&c, &list), "");
    }

    #[test]
    fn the_battery_reports_each_failure_with_its_category_and_check() {
        let found = check(&brain());
        let has = |key: &str, chk: &str, part: &str| {
            found
                .iter()
                .any(|(k, c, m)| *k == key && *c == chk && m.contains(part))
        };
        assert!(has("good_practices", "one-kind", "neither"), "{found:?}");
        assert!(
            has("preferences", "one-kind", "listed 2 times"),
            "{found:?}"
        );
        assert!(has("static_rules", "unique-names", "`Alpha`"), "{found:?}");
        assert!(
            has("static_rules", "solves-a-problem", "`static-rule-beta`"),
            "{found:?}"
        );
        assert!(
            has("preferences", "rendered", "type `preference`"),
            "{found:?}"
        );
        assert!(!has("static_rules", "rendered", ""), "{found:?}");
    }

    #[test]
    fn unknown_kinds_are_entries_that_are_no_type() {
        let c = json!({"config": {"obligatory": ["static_rule", "primary.nowhere"]}});
        assert_eq!(
            unknown_kinds(&c),
            vec![("obligatory", "primary.nowhere".to_string())]
        );
    }

    // ---------- the ladder of stars ----------

    type Rules<'a> = &'a [(&'a str, &'a str, bool)];

    /// A brain with, per category, `(rule text, formula, fresh hash)` rules; every category is
    /// obligatory and shown; `solved` names the rules some problem solves.
    fn toy(cats: &[(&str, Rules)], solved: &[&str]) -> Value {
        let mut agents = serde_json::Map::new();
        let mut paths = Vec::new();
        let mut blocks = Vec::new();
        for (key, rules) in cats {
            let items: Vec<&str> = rules.iter().map(|r| r.0).collect();
            let formal: serde_json::Map<String, Value> = rules
                .iter()
                .filter(|r| !r.1.is_empty())
                .map(|(text, f, fresh)| {
                    let hash = if *fresh {
                        crate::formal::text_hash(text)
                    } else {
                        "0123456789abcdef".to_string()
                    };
                    // "@union" marks a rule discharged by the union check.
                    let v = if *f == "@union" {
                        json!({"discharged_by": "union", "text_hash": hash})
                    } else {
                        json!({"formula": f, "text_hash": hash})
                    };
                    (rule_name(text).to_string(), v)
                })
                .collect();
            agents.insert(
                (*key).to_string(),
                json!({"items": items, "formal": formal}),
            );
            paths.push(path_of(key));
            blocks.push(json!({"type": "fantastics", "fantastic_type": path_of(key)}));
        }
        let mut c = json!({
            "config": {"obligatory": paths, "atoms": [
                {"name": "x", "descr_+": "It is on.", "descr_-": "It is off."},
                {"name": "y", "descr_+": "It is up.", "descr_-": "It is down."}
            ]},
            "primary": {
                "agents-md": agents,
                "problems": {"items": {"p": {"solved_by": solved}}},
                "docs": {"content": {"agents_md": {"sections": [{"blocks": blocks}]}}}
            }
        });
        testing::sync(&mut c);
        c
    }

    fn has_clause(cfg: &Value, rule: &str) -> bool {
        let all = stars(cfg, &Lean::Passed);
        all.iter().find(|s| s.rule == rule).unwrap().formal == Formal::Clause
    }

    fn star_of(cfg: &Value, lean: &Lean, rule: &str) -> (u8, String) {
        let all = stars(cfg, lean);
        let s = all.iter().find(|s| s.rule == rule).unwrap();
        (s.stars, s.why.clone())
    }

    const SKIP: &str = "lake not installed";

    #[test]
    fn stars_climb_one_step_at_a_time() {
        let skipped = Lean::Skipped(SKIP.to_string());
        let good = &[("Alpha: a.", "x", true)][..];
        let c = toy(&[("static_rules", good)], &["Alpha"]);
        assert_eq!(star_of(&c, &skipped, "Alpha"), (4, SKIP.to_string()));
        assert_eq!(star_of(&c, &Lean::Passed, "Alpha"), (5, String::new()));
        let failed = Lean::Failed("lake build failed".to_string());
        assert_eq!(
            star_of(&c, &failed, "Alpha"),
            (4, "lake build failed".to_string())
        );
        // No problem solved: not even declared.
        let c = toy(&[("static_rules", good)], &[]);
        let (n, why) = star_of(&c, &Lean::Passed, "Alpha");
        assert_eq!(n, 0);
        assert!(why.contains("solves no problem"), "{why}");
        // No clause: declared only.
        let c = toy(&[("static_rules", &[("Alpha: a.", "", true)])], &["Alpha"]);
        let (n, why) = star_of(&c, &Lean::Passed, "Alpha");
        assert_eq!((n, why.as_str()), (1, "no formal clause (prose only)"));
        assert!(!has_clause(&c, "Alpha"));
        // Stale clause.
        let c = toy(
            &[("static_rules", &[("Alpha: a.", "x", false)])],
            &["Alpha"],
        );
        let (n, why) = star_of(&c, &Lean::Passed, "Alpha");
        assert_eq!(n, 1);
        assert!(why.contains("stale"), "{why}");
        assert!(has_clause(&c, "Alpha"));
        // Tautology.
        let c = toy(
            &[("static_rules", &[("Alpha: a.", "x | !x", true)])],
            &["Alpha"],
        );
        let (n, why) = star_of(&c, &Lean::Passed, "Alpha");
        assert_eq!(n, 1);
        assert!(why.contains("tautology"), "{why}");
    }

    #[test]
    fn a_contradiction_in_the_category_stops_at_two_and_across_categories_at_three() {
        let both = &[("Alpha: a.", "x", true), ("Beta: b.", "!x", true)][..];
        let c = toy(&[("static_rules", both)], &["Alpha", "Beta"]);
        for rule in ["Alpha", "Beta"] {
            let (n, why) = star_of(&c, &Lean::Passed, rule);
            assert_eq!(n, 2, "{rule}");
            assert!(why.contains("contradiction between"), "{why}");
        }
        let c = toy(
            &[
                ("static_rules", &[("Alpha: a.", "x", true)][..]),
                ("dynamic_premises", &[("Gamma: g.", "!x", true)][..]),
            ],
            &["Alpha", "Gamma"],
        );
        for rule in ["Alpha", "Gamma"] {
            let (n, why) = star_of(&c, &Lean::Passed, rule);
            assert_eq!(n, 3, "{rule}");
            assert!(why.contains("contradiction between"), "{why}");
        }
    }

    /// A brain whose static_rules hold `a`, dynamic_premises hold `g` and a union mark `Mark`.
    fn marked(a: &str, g: &str, fresh: bool) -> Value {
        toy(
            &[
                ("static_rules", &[("Alpha: a.", a, true)][..]),
                (
                    "dynamic_premises",
                    &[("Gamma: g.", g, true), ("Mark: u.", "@union", fresh)][..],
                ),
            ],
            &["Alpha", "Gamma", "Mark"],
        )
    }

    #[test]
    fn a_union_mark_climbs_with_the_union_check() {
        let c = marked("x", "x", true);
        let skipped = Lean::Skipped(SKIP.to_string());
        assert_eq!(star_of(&c, &Lean::Passed, "Mark"), (5, String::new()));
        assert_eq!(star_of(&c, &skipped, "Mark"), (4, SKIP.to_string()));
        let all = stars(&c, &Lean::Passed);
        let m = all.iter().find(|s| s.rule == "Mark").unwrap();
        assert_eq!(m.formal, Formal::Union);
        // A union contradiction no category sees stops the mark at three.
        let c = marked("x & y", "!x & y", true);
        let (n, why) = star_of(&c, &Lean::Passed, "Mark");
        assert_eq!(n, 3);
        assert!(why.contains("contradiction between"), "{why}");
        // A stale mark is declared only.
        let c = marked("x", "x", false);
        let (n, why) = star_of(&c, &Lean::Passed, "Mark");
        assert_eq!(n, 1);
        assert!(why.contains("stale"), "{why}");
        // No atom shared by two categories: the union check proves nothing more.
        let c = marked("x", "y", true);
        let (n, why) = star_of(&c, &Lean::Passed, "Mark");
        assert_eq!(n, 1);
        assert!(why.contains("the union check is vacuous"), "{why}");
    }

    #[test]
    fn a_failure_is_certified_by_lean_only_when_lean_passed_and_the_theorem_exists() {
        let both = &[("Alpha: a.", "x", true), ("Beta: b.", "!x", true)][..];
        let c = toy(&[("static_rules", both)], &["Alpha", "Beta"]);
        let (_, why) = star_of(&c, &Lean::Passed, "Alpha");
        assert!(why.ends_with("(certified by Lean)"), "{why}");
        let (_, why) = star_of(&c, &Lean::Skipped(SKIP.to_string()), "Alpha");
        assert!(!why.contains("certified by Lean"), "{why}");
        let c = toy(
            &[("static_rules", &[("Alpha: a.", "x | !x", true)][..])],
            &["Alpha"],
        );
        let (_, why) = star_of(&c, &Lean::Passed, "Alpha");
        assert!(why.ends_with("(certified by Lean)"), "{why}");
        let (_, why) = star_of(&c, &Lean::Failed("no".to_string()), "Alpha");
        assert!(!why.contains("certified by Lean"), "{why}");
        // The same failure without its theorem in the Lean text is not certified.
        assert!(!certified_by_lean(
            "",
            "static_rules",
            None,
            "contradiction between `Alpha`, `Beta` (configs: no params)"
        ));
    }

    fn has(cfg: &Value, key: &str, check: &str, part: &str) -> bool {
        let f = get(cfg, CATEGORIES.iter().find(|c| **c == key).unwrap());
        let run = CHECKS.iter().find(|(n, _)| *n == check).unwrap().1;
        run(cfg, &f).iter().any(|m| m.contains(part))
    }

    #[test]
    fn formal_covered_wants_a_clause_or_a_mark_for_every_rule() {
        let c = toy(
            &[(
                "static_rules",
                &[("Alpha: a.", "x", true), ("Beta: b.", "", true)][..],
            )],
            &["Alpha", "Beta"],
        );
        assert!(has(
            &c,
            "static_rules",
            "formal-covered",
            "`Beta` has no formal clause nor union mark (prose only)"
        ));
        assert!(!has(&c, "static_rules", "formal-covered", "`Alpha`"));
        let c = toy(
            &[(
                "static_rules",
                &[("Alpha: a.", "x", true), ("Beta: b.", "@union", true)][..],
            )],
            &["Alpha", "Beta"],
        );
        assert!(!has(&c, "static_rules", "formal-covered", "has no formal"));
    }

    #[test]
    fn clause_fresh_wants_the_stored_hash_to_match_the_text() {
        let c = toy(
            &[("static_rules", &[("Alpha: a.", "x", false)][..])],
            &["Alpha"],
        );
        assert!(has(
            &c,
            "static_rules",
            "clause-fresh",
            "`Alpha` [clause-stale]"
        ));
        let c = toy(
            &[("static_rules", &[("Alpha: a.", "x", true)][..])],
            &["Alpha"],
        );
        assert!(!has(&c, "static_rules", "clause-fresh", "stale"));
        let c = toy(
            &[("static_rules", &[("Alpha: a.", "@union", false)][..])],
            &["Alpha"],
        );
        assert!(has(&c, "static_rules", "clause-fresh", "[clause-stale]"));
    }

    fn with_texts(a: &str) -> Value {
        let mut c = json!({
            "config": {"obligatory": ["primary.agents-md.static_rules"], "keep": 1, "paths": {"lean": "agents/lean"}},
            "structure": [
                {"path": "agents/", "type": "dir"},
                {"path": "memory.json", "type": "file"}
            ],
            "params": {"interruptors": {"primary.mode.demo": "enabled"}},
            "primary": {
                "structure": {"memory.json": {"description": "the memory"}},
                "agents-md": {"static_rules": {"items": [a, "Beta: b."]}},
                "docs": {"content": {"agents_md": {"sections": [{"title": "Reglas - estáticas", "blocks": []}]}}}
            }
        });
        testing::sync(&mut c);
        c
    }

    #[test]
    fn references_must_point_at_something_that_exists() {
        let ok = with_texts("Alpha: (see Beta) (see Reglas - estáticas) (see `agents/BUILD.md`) `config.keep` `primary.mode.demo` `memory.json` `agents/skills/<name>` `a b/c` `agents/BUILD.md`.");
        assert!(
            references(&ok, &get(&ok, "static_rules")).is_empty(),
            "{:?}",
            references(&ok, &get(&ok, "static_rules"))
        );
        let bad = with_texts("Alpha: (see Nowhere) `config.gone` `data.gone` `src/lib.rs`.");
        assert!(has(
            &bad,
            "static_rules",
            "references",
            "`Alpha`: (see Nowhere) names no rule, AGENTS.md section or listed path"
        ));
        assert!(has(
            &bad,
            "static_rules",
            "references",
            "`Alpha`: `config.gone` is not a field of the memory nor a param"
        ));
        assert!(has(
            &bad,
            "static_rules",
            "references",
            "`Alpha`: `data.gone` is not a field of the memory nor a param"
        ));
        assert!(has(
            &bad,
            "static_rules",
            "references",
            "`Alpha`: `src/lib.rs` is not a path of config.structure"
        ));
        let missing = with_texts("Alpha: (see `agents/no-such-file.md`) `agents/no-such-file.md`.");
        assert!(has(
            &missing,
            "static_rules",
            "references",
            "`Alpha`: `agents/no-such-file.md` is not a path of config.structure"
        ));
        assert!(has(
            &missing,
            "static_rules",
            "references",
            "`Alpha`: (see `agents/no-such-file.md`) names no rule, AGENTS.md section or listed path"
        ));
        let odd = with_texts("Alpha: `config.keep and more.");
        assert!(has(
            &odd,
            "static_rules",
            "references",
            "odd number of backticks"
        ));
        // Memory paths with dots in a key, typos that end like a file, and file names.
        let bad = |t: &str| {
            let c = with_texts(&format!("Alpha: `{t}`."));
            has(
                &c,
                "static_rules",
                "references",
                "is not a field of the memory",
            )
        };
        assert!(bad("config.path.lean"));
        assert!(!bad("config.keep"));
        assert!(!bad("config.paths.lean"));
        assert!(!bad("data.json"));
        assert!(bad("primary.structure.nothere.json"));
        assert!(!bad("primary.structure.memory.json"));
        // Not references: a URL, a fraction, an absolute path of the machine, a file name.
        let skip = with_texts(
            "Alpha: `https://github.com/leanprover/lean4` `1/3` `/etc/nixos` `data.json`.",
        );
        assert!(references(&skip, &get(&skip, "static_rules")).is_empty());
    }
}
