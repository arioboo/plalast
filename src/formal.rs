//! Propositional formulas for the rules of AGENTS.md: a small parser, an evaluator, a SAT-based
//! `solve` (the smallest model under fixed atoms) and `conflict` (a minimal set of rules that
//! cannot hold together), pure and without side effects. Syntax: atoms `[a-z][a-z0-9_]*`, `true`, `false`, `!`, `&`, `|`, `->`,
//! `<->` and parentheses; precedence `!` > `&` > `|` > `->` > `<->`, with `->` right associative.
//!
//! The memory holds them as clauses: `primary.agents-md.atoms` declares the atoms and each
//! category may hold a `formal` map (rule name to `{formula, text_hash}`). [`load_atoms`] and
//! [`load_clauses`] read and check them, collecting every error; [`text_hash`] hashes a rule text.

use std::collections::{BTreeMap, BTreeSet};

use crate::verified::{eval_v, exists_model, VFormula};
use serde_json::Value;

/// A literal in DIMACS style: variable number from 1, negative for the negation.
type Lit = i32;

/// A propositional formula.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Formula {
    Atom(String),
    Not(Box<Formula>),
    And(Box<Formula>, Box<Formula>),
    Or(Box<Formula>, Box<Formula>),
    Implies(Box<Formula>, Box<Formula>),
    Iff(Box<Formula>, Box<Formula>),
    Const(bool),
}

/// A truth value for each atom, by name.
pub type Assignment = BTreeMap<String, bool>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    Name(String),
    Not,
    And,
    Or,
    Implies,
    Iff,
    Open,
    Close,
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let cs: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let rest = |s: &str| cs[i..].iter().collect::<String>().starts_with(s);
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_lowercase() {
            let start = i;
            while i < cs.len()
                && (cs[i].is_ascii_lowercase() || cs[i].is_ascii_digit() || cs[i] == '_')
            {
                i += 1;
            }
            out.push(Tok::Name(cs[start..i].iter().collect()));
        } else if rest("<->") {
            out.push(Tok::Iff);
            i += 3;
        } else if rest("->") {
            out.push(Tok::Implies);
            i += 2;
        } else {
            out.push(match c {
                '!' => Tok::Not,
                '&' => Tok::And,
                '|' => Tok::Or,
                '(' => Tok::Open,
                ')' => Tok::Close,
                _ => return Err(format!("unexpected `{c}` in `{src}`")),
            });
            i += 1;
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn eat(&mut self, t: &Tok) -> bool {
        if self.toks.get(self.pos) == Some(t) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn iff(&mut self) -> Result<Formula, String> {
        let mut l = self.implies()?;
        while self.eat(&Tok::Iff) {
            l = Formula::Iff(Box::new(l), Box::new(self.implies()?));
        }
        Ok(l)
    }

    fn implies(&mut self) -> Result<Formula, String> {
        let l = self.or()?;
        if self.eat(&Tok::Implies) {
            return Ok(Formula::Implies(Box::new(l), Box::new(self.implies()?)));
        }
        Ok(l)
    }

    fn or(&mut self) -> Result<Formula, String> {
        let mut l = self.and()?;
        while self.eat(&Tok::Or) {
            l = Formula::Or(Box::new(l), Box::new(self.and()?));
        }
        Ok(l)
    }

    fn and(&mut self) -> Result<Formula, String> {
        let mut l = self.not()?;
        while self.eat(&Tok::And) {
            l = Formula::And(Box::new(l), Box::new(self.not()?));
        }
        Ok(l)
    }

    fn not(&mut self) -> Result<Formula, String> {
        if self.eat(&Tok::Not) {
            return Ok(Formula::Not(Box::new(self.not()?)));
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Formula, String> {
        match self.toks.get(self.pos).cloned() {
            Some(Tok::Name(n)) => {
                self.pos += 1;
                Ok(match n.as_str() {
                    "true" => Formula::Const(true),
                    "false" => Formula::Const(false),
                    _ => Formula::Atom(n),
                })
            }
            Some(Tok::Open) => {
                self.pos += 1;
                let f = self.iff()?;
                if self.eat(&Tok::Close) {
                    Ok(f)
                } else {
                    Err("missing `)`".to_string())
                }
            }
            Some(t) => Err(format!("unexpected {t:?}")),
            None => Err("the formula ends too soon".to_string()),
        }
    }
}

/// Parses a formula; any malformed text is an `Err`, never a panic. Grammar, from the loosest to
/// the tightest: `<->` (left), `->` (right), `|` (left), `&` (left), `!` (prefix), then atoms,
/// `true`, `false` and parentheses. The Lean header of [`lean`] declares the same precedences
/// and associativities for `⇔` and `⇒`, and Lean re-reads every formula (see [`lean_text`]).
pub fn parse(src: &str) -> Result<Formula, String> {
    let mut p = Parser {
        toks: lex(src)?,
        pos: 0,
    };
    let f = p.iff().map_err(|e| format!("`{src}`: {e}"))?;
    if p.pos != p.toks.len() {
        return Err(format!("`{src}`: unexpected {:?}", p.toks[p.pos]));
    }
    Ok(f)
}

/// The formula as the verified evaluator reads it (`crate::verified::VFormula`): each atom is
/// its position in `index`. An atom with no position is an `Err`.
fn indexed(f: &Formula, index: &BTreeMap<String, usize>) -> Result<VFormula, String> {
    let b = |x: &Formula| indexed(x, index).map(Box::new);
    Ok(match f {
        Formula::Atom(n) => VFormula::Atom(
            *index
                .get(n)
                .ok_or_else(|| format!("atom `{n}` has no value"))?,
        ),
        Formula::Const(c) => VFormula::Const(*c),
        Formula::Not(x) => VFormula::Not(b(x)?),
        Formula::And(x, y) => VFormula::And(b(x)?, b(y)?),
        Formula::Or(x, y) => VFormula::Or(b(x)?, b(y)?),
        Formula::Implies(x, y) => VFormula::Implies(b(x)?, b(y)?),
        Formula::Iff(x, y) => VFormula::Iff(b(x)?, b(y)?),
    })
}

/// The truth value of `f` under `a`; an atom missing from `a` is an `Err`. It runs the evaluator
/// proven in Verus (`crate::verified::eval_v`).
pub fn eval(f: &Formula, a: &Assignment) -> Result<bool, String> {
    let index: BTreeMap<String, usize> =
        a.keys().enumerate().map(|(i, n)| (n.clone(), i)).collect();
    let values: Vec<bool> = a.values().copied().collect();
    let v = indexed(f, &index)?;
    eval_v(&v, &values).ok_or_else(|| "atom index out of range".to_string())
}

/// The names of the atoms of `f`.
#[must_use]
pub fn atoms(f: &Formula) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    collect(f, &mut out);
    out
}

fn collect(f: &Formula, out: &mut BTreeSet<String>) {
    match f {
        Formula::Atom(n) => {
            out.insert(n.clone());
        }
        Formula::Const(_) => {}
        Formula::Not(x) => collect(x, out),
        Formula::And(x, y) | Formula::Or(x, y) | Formula::Implies(x, y) | Formula::Iff(x, y) => {
            collect(x, out);
            collect(y, out);
        }
    }
}

/// Tseitin encoder: one solver variable per atom (in name order) and one per inner node, so the
/// clauses grow linearly with the formula.
struct Encoder {
    clauses: Vec<Vec<Lit>>,
    vars: BTreeMap<String, Lit>,
    next: usize,
}

impl Encoder {
    fn fresh(&mut self) -> Lit {
        self.next += 1;
        Lit::try_from(self.next).expect("too many variables")
    }

    fn clause(&mut self, c: &[Lit]) {
        self.clauses.push(c.to_vec());
    }

    fn encode(&mut self, f: &Formula) -> Lit {
        match f {
            Formula::Atom(n) => self.vars[n],
            Formula::Const(b) => {
                let t = self.fresh();
                self.clause(&[t]);
                if *b {
                    t
                } else {
                    -t
                }
            }
            Formula::Not(x) => -self.encode(x),
            Formula::And(x, y) => {
                let (a, b, g) = (self.encode(x), self.encode(y), self.fresh());
                self.clause(&[-g, a]);
                self.clause(&[-g, b]);
                self.clause(&[g, -a, -b]);
                g
            }
            Formula::Or(x, y) => {
                let (a, b, g) = (self.encode(x), self.encode(y), self.fresh());
                self.clause(&[-g, a, b]);
                self.clause(&[g, -a]);
                self.clause(&[g, -b]);
                g
            }
            Formula::Implies(x, y) => {
                let (a, b, g) = (self.encode(x), self.encode(y), self.fresh());
                self.clause(&[-g, -a, b]);
                self.clause(&[g, a]);
                self.clause(&[g, -b]);
                g
            }
            Formula::Iff(x, y) => {
                let (a, b, g) = (self.encode(x), self.encode(y), self.fresh());
                self.clause(&[-g, -a, b]);
                self.clause(&[-g, a, -b]);
                self.clause(&[g, a, b]);
                self.clause(&[g, -a, -b]);
                g
            }
        }
    }

    /// Whether the clauses have a model under the `fixed` literals, which CaDiCaL takes as
    /// assumptions. A fresh solver per call.
    fn sat(&self, fixed: &[Lit]) -> bool {
        let mut solver: cadical::Solver = cadical::Solver::new();
        for c in &self.clauses {
            solver.add_clause(c.iter().copied());
        }
        // No answer is a bug: panic, because `false` would report a false contradiction.
        solver
            .solve_with(fixed.iter().copied())
            .expect("cadical gave no answer")
    }
}

/// The lexicographically smallest model of all of `fs` that agrees with `fixed`: atoms in name
/// order, each `false` unless that makes the rest unsatisfiable. Every atom of `fs` and `fixed`
/// is assigned. `None` when there is no model. Deterministic.
#[must_use]
pub fn solve(fs: &[Formula], fixed: &Assignment) -> Option<Assignment> {
    let mut names: BTreeSet<String> = fixed.keys().cloned().collect();
    for f in fs {
        names.extend(atoms(f));
    }
    let mut enc = Encoder {
        clauses: Vec::new(),
        vars: BTreeMap::new(),
        next: 0,
    };
    for n in &names {
        let l = enc.fresh();
        enc.vars.insert(n.clone(), l);
    }
    for f in fs {
        let root = enc.encode(f);
        enc.clause(&[root]);
    }
    // Every fixed literal goes in first, so the greedy choice of the free atoms sees all of them.
    let mut decided: Vec<Lit> = Vec::new();
    for (n, v) in fixed {
        let l = enc.vars[n];
        decided.push(if *v { l } else { -l });
    }
    if !enc.sat(&decided) {
        return None;
    }
    let mut model: Assignment = fixed.clone();
    for n in names.iter().filter(|n| !fixed.contains_key(*n)) {
        let l = enc.vars[n];
        decided.push(-l);
        let value = enc.sat(&decided);
        if !value {
            *decided.last_mut()? = l;
        }
        model.insert(n.clone(), !value);
    }
    Some(model)
}

/// The names of a minimal set of `rules` that cannot hold together under `fixed` (deletion-based:
/// each rule, in the given order, is dropped if the rest is still unsatisfiable). Empty when the
/// rules are satisfiable.
#[must_use]
pub fn conflict<'a>(rules: &'a [(String, Formula)], fixed: &Assignment) -> Vec<&'a str> {
    let formulas = |keep: &[bool]| -> Vec<Formula> {
        rules
            .iter()
            .zip(keep)
            .filter(|(_, k)| **k)
            .map(|((_, f), _)| f.clone())
            .collect()
    };
    let mut keep = vec![true; rules.len()];
    if solve(&formulas(&keep), fixed).is_some() {
        return Vec::new();
    }
    for i in 0..rules.len() {
        keep[i] = false;
        if solve(&formulas(&keep), fixed).is_some() {
            keep[i] = true;
        }
    }
    rules
        .iter()
        .zip(&keep)
        .filter(|(_, k)| **k)
        .map(|((n, _), _)| n.as_str())
        .collect()
}

// ---------- clauses and atoms in the memory ----------

/// The hash of a rule text: FNV-1a 64 over the text with its whitespace normalized (runs of
/// whitespace become one space, the ends are trimmed), as 16 lowercase hex digits. A clause
/// stores it to tell, later, that the rule it models has changed.
#[must_use]
pub fn text_hash(text: &str) -> String {
    let norm = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in norm.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// One clause: the propositional model of one rule of a category of AGENTS.md, with the hash of
/// the rule text it models.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    pub category: &'static str,
    pub rule: String,
    pub formula: Formula,
    /// The formula as written in the memory (what the parser read).
    pub source: String,
    pub text_hash: String,
}

/// The atoms declared in `primary.agents-md.atoms`: their names, the `(atom, param path)` pairs
/// of those tied to a boolean param, and the groups of `primary.agents-md.atom_groups` if any.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Atoms {
    pub names: BTreeSet<String>,
    pub params: Vec<(String, String)>,
    pub groups: Vec<Vec<String>>,
}

const ATOMS_PATH: &str = "primary.agents-md.atoms";
const GROUPS_PATH: &str = "primary.agents-md.atom_groups";

/// Words Lean reads as syntax: an atom with one of these names could not be written bare in the
/// formula text that Lean re-parses.
const LEAN_KEYWORDS: [&str; 47] = [
    "abbrev",
    "and",
    "at",
    "axiom",
    "by",
    "calc",
    "class",
    "deriving",
    "def",
    "do",
    "else",
    "end",
    "example",
    "exists",
    "for",
    "from",
    "fun",
    "have",
    "if",
    "import",
    "in",
    "inductive",
    "infix",
    "infixl",
    "infixr",
    "instance",
    "let",
    "local",
    "macro",
    "match",
    "mutual",
    "namespace",
    "not",
    "notation",
    "open",
    "or",
    "prefix",
    "section",
    "show",
    "structure",
    "then",
    "theorem",
    "variable",
    "where",
    "with",
    "using",
    "return",
];

fn is_atom_name(n: &str) -> bool {
    let mut cs = n.chars();
    cs.next().is_some_and(|c| c.is_ascii_lowercase())
        && cs.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && n != "true"
        && n != "false"
}

fn nonblank<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty())
}

/// Reads `primary.agents-md.atoms` (and `atom_groups`, if present) from the joined brain,
/// collecting every error. Absent atoms give the empty set.
///
/// # Errors
/// Every malformed declaration, each message starting with the path it is about.
pub fn load_atoms(cfg: &Value) -> Result<Atoms, Vec<String>> {
    let (out, errs) = read_atoms(cfg);
    if errs.is_empty() {
        Ok(out)
    } else {
        Err(errs)
    }
}

/// The atoms that loaded and every error found: the names stay usable for other checks even
/// when some declaration is bad.
fn read_atoms(cfg: &Value) -> (Atoms, Vec<String>) {
    let mut out = Atoms::default();
    let mut errs = Vec::new();
    let md = &cfg["primary"]["agents-md"];
    match md.get("atoms") {
        None => {}
        Some(Value::Array(list)) => {
            for (i, a) in list.iter().enumerate() {
                read_atom(cfg, i, a, &mut out, &mut errs);
            }
        }
        Some(_) => errs.push(format!("{ATOMS_PATH}: must be a list of objects")),
    }
    match md.get("atom_groups") {
        None => {}
        Some(Value::Array(gs)) => {
            for (i, g) in gs.iter().enumerate() {
                let names: Vec<String> = g
                    .as_array()
                    .map(|l| {
                        l.iter()
                            .filter_map(Value::as_str)
                            .map(String::from)
                            .collect()
                    })
                    .unwrap_or_default();
                if names.len() < 2 || g.as_array().is_none_or(|l| l.len() != names.len()) {
                    errs.push(format!(
                        "{GROUPS_PATH}[{i}]: a group is a list of at least 2 atom names"
                    ));
                    continue;
                }
                for n in &names {
                    if !out.names.contains(n) {
                        errs.push(format!(
                            "{GROUPS_PATH}[{i}]: atom `{n}` is not declared in {ATOMS_PATH}"
                        ));
                    }
                }
                out.groups.push(names);
            }
        }
        Some(_) => errs.push(format!(
            "{GROUPS_PATH}: must be a list of lists of atom names"
        )),
    }
    (out, errs)
}

fn read_atom(cfg: &Value, i: usize, a: &Value, out: &mut Atoms, errs: &mut Vec<String>) {
    if !a.is_object() {
        errs.push(format!("{ATOMS_PATH}[{i}]: must be an object"));
        return;
    }
    let Some(name) = a.get("name").and_then(Value::as_str) else {
        errs.push(format!("{ATOMS_PATH}[{i}]: `name` is missing"));
        return;
    };
    if !is_atom_name(name) {
        errs.push(format!(
            "{ATOMS_PATH}[{i}]: name `{name}` must be lowercase snake case ([a-z][a-z0-9_]*) and not true or false"
        ));
        return;
    }
    if LEAN_KEYWORDS.contains(&name) {
        errs.push(format!(
            "{ATOMS_PATH}[{i}]: name `{name}` is a Lean keyword, so the generated Lean could not use it bare"
        ));
        return;
    }
    if !out.names.insert(name.to_string()) {
        errs.push(format!("{ATOMS_PATH}: atom `{name}` is declared twice"));
        return;
    }
    for d in ["descr_+", "descr_-"] {
        if nonblank(a, d).is_none() {
            errs.push(format!("{ATOMS_PATH}: atom `{name}` has no `{d}`"));
        }
    }
    if let Some(p) = a.get("param") {
        let Some(p) = p.as_str() else {
            errs.push(format!(
                "{ATOMS_PATH}: param of atom `{name}` must be a string"
            ));
            return;
        };
        match crate::lookup(cfg, p) {
            None => errs.push(format!(
                "{ATOMS_PATH}: param `{p}` of atom `{name}` does not resolve"
            )),
            Some(v) if !v.is_boolean() => {
                errs.push(format!(
                    "{ATOMS_PATH}: param `{p}` of atom `{name}` is not a boolean"
                ));
            }
            Some(_) => {
                if let Some((other, _)) = out.params.iter().find(|(_, q)| q == p) {
                    errs.push(format!(
                        "{ATOMS_PATH}: param `{p}` is set by atoms `{other}` and `{name}`"
                    ));
                } else {
                    out.params.push((name.to_string(), p.to_string()));
                }
            }
        }
    }
}

/// Reads the `formal` map of every category of AGENTS.md (`primary.agents-md.<key>.formal`):
/// rule name to `{formula, text_hash}`. Output order: category order, then the rule's position
/// in `items`. Every error is collected, none panics. The stored hash is not compared with the
/// rule text here.
///
/// # Errors
/// Atom errors (see [`load_atoms`]) and every malformed clause.
pub fn load_clauses(cfg: &Value) -> Result<Vec<Clause>, Vec<String>> {
    let (out, errs) = read_clauses(cfg);
    if errs.is_empty() {
        Ok(out)
    } else {
        Err(errs)
    }
}

/// The clauses that loaded and every error found (atom errors first): the good clauses stay
/// usable for the checks even when others are bad.
#[must_use]
pub fn read_clauses(cfg: &Value) -> (Vec<Clause>, Vec<String>) {
    let (atoms, mut errs) = read_atoms(cfg);
    let mut out = Vec::new();
    for key in crate::fantastic::CATEGORIES {
        let Some(formal) = cfg["primary"]["agents-md"][key].get("formal") else {
            continue;
        };
        let base = format!("{}.formal", crate::fantastic::path_of(key));
        let Some(map) = formal.as_object() else {
            errs.push(format!("{base}: must be an object of rule name to clause"));
            continue;
        };
        let names: Vec<&str> = crate::fantastic::get(cfg, key)
            .rules
            .iter()
            .map(|r| r.name)
            .collect();
        let mut found = Vec::new();
        for (rule, v) in map {
            let at = format!("{base}.`{rule}`");
            if !names.contains(&rule.as_str()) {
                let other = crate::fantastic::CATEGORIES.into_iter().find(|c| {
                    crate::fantastic::get(cfg, c)
                        .rules
                        .iter()
                        .any(|r| r.name == rule)
                });
                errs.push(match other {
                    Some(c) => format!(
                        "{at}: orphan clause: `{rule}` is not a rule of {key}, it is a rule of {c}"
                    ),
                    None => format!("{at}: orphan clause: `{rule}` is not a rule of {key}"),
                });
                continue;
            }
            if v.get("discharged_by").is_some() {
                read_mark(v, &at, &mut errs);
                continue;
            }
            if let Some(c) = read_clause(key, rule, v, &at, &atoms, &mut errs) {
                found.push(c);
            }
        }
        found.sort_by_key(|c| names.iter().position(|n| *n == c.rule));
        out.extend(found);
    }
    (out, errs)
}

/// Checks a `{discharged_by: "union", text_hash}` mark; the errors go to `errs`. Returns whether
/// the mark is valid (a valid mark is not a clause: it never enters the union or the space).
fn read_mark(v: &Value, at: &str, errs: &mut Vec<String>) -> bool {
    let mut ok = true;
    if !v.is_object() {
        errs.push(format!("{at}: must be an object"));
        return false;
    }
    if v.get("discharged_by").and_then(Value::as_str) != Some("union") {
        errs.push(format!("{at}: `discharged_by` must be \"union\""));
        ok = false;
    }
    if v.get("formula").is_some() {
        errs.push(format!(
            "{at}: a clause has either `formula` or `discharged_by`, not both"
        ));
        ok = false;
    }
    let hash = v.get("text_hash").and_then(Value::as_str).unwrap_or("");
    if hash.len() != 16 || !hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) {
        errs.push(format!(
            "{at}: `text_hash` must be exactly 16 lowercase hex digits"
        ));
        ok = false;
    }
    ok
}

/// A rule whose content is the consistency of all the clauses together: it has no formula, the
/// union check certifies it (`{discharged_by: "union", text_hash}` in the `formal` map).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discharged {
    pub category: &'static str,
    pub rule: String,
    pub text_hash: String,
}

/// The valid `discharged_by: "union"` marks, in category order and then the order of the rules.
#[must_use]
pub fn discharged(cfg: &Value) -> Vec<Discharged> {
    let mut out = Vec::new();
    for key in crate::fantastic::CATEGORIES {
        let Some(map) = cfg["primary"]["agents-md"][key]
            .get("formal")
            .and_then(Value::as_object)
        else {
            continue;
        };
        for r in crate::fantastic::get(cfg, key).rules {
            let Some(v) = map.get(r.name) else { continue };
            if v.get("discharged_by").is_some() && read_mark(v, "", &mut Vec::new()) {
                out.push(Discharged {
                    category: key,
                    rule: r.name.to_string(),
                    text_hash: v["text_hash"].as_str().unwrap_or("").to_string(),
                });
            }
        }
    }
    out
}

fn read_clause(
    key: &'static str,
    rule: &str,
    v: &Value,
    at: &str,
    atoms_decl: &Atoms,
    errs: &mut Vec<String>,
) -> Option<Clause> {
    if !v.is_object() {
        errs.push(format!(
            "{at}: must be an object with `formula` and `text_hash`"
        ));
        return None;
    }
    let mut ok = true;
    if rule.contains(['«', '»', '\n', '\r']) {
        errs.push(format!(
            "{at}: a rule name with `«`, `»` or a line break cannot be written in the generated Lean"
        ));
        ok = false;
    }
    let hash = v.get("text_hash").and_then(Value::as_str).unwrap_or("");
    if hash.len() != 16 || !hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) {
        errs.push(format!(
            "{at}: `text_hash` must be exactly 16 lowercase hex digits"
        ));
        ok = false;
    }
    let formula = match v.get("formula").and_then(Value::as_str) {
        None => {
            errs.push(format!("{at}: `formula` is missing or not a string"));
            return None;
        }
        Some(src) => match parse(src) {
            Ok(f) => f,
            Err(e) => {
                errs.push(format!("{at}: formula does not parse: {e}"));
                return None;
            }
        },
    };
    for n in atoms(&formula) {
        if !atoms_decl.names.contains(&n) {
            errs.push(format!("{at}: atom `{n}` is not declared in {ATOMS_PATH}"));
            ok = false;
        }
    }
    ok.then(|| Clause {
        category: key,
        rule: rule.to_string(),
        formula,
        source: v["formula"].as_str().unwrap_or("").to_string(),
        text_hash: hash.to_string(),
    })
}

// ---------- checks over the clauses ----------

/// Most free atoms an UNSAT answer is re-checked by enumeration with (2^20 evaluations).
const MAX_ENUM: usize = 20;
/// Most config atoms (param atoms and group atoms) whose assignments are enumerated.
const MAX_CONFIG_ATOMS: usize = 12;

/// The declared atoms that loaded, as the checks read them.
#[must_use]
pub fn declared(cfg: &Value) -> Atoms {
    read_atoms(cfg).0
}

/// Every error of reading the atoms (declarations and groups), as [`load_atoms`] words them.
#[must_use]
pub fn atom_errors(cfg: &Value) -> Vec<String> {
    read_atoms(cfg).1
}

/// The errors of reading the clauses of category `key` (they start with its `.formal` path).
#[must_use]
pub fn wellformed(cfg: &Value, key: &str) -> Vec<String> {
    let base = format!("{}.formal", crate::fantastic::path_of(key));
    read_clauses(cfg)
        .1
        .into_iter()
        .filter(|e| e.starts_with(&base))
        .collect()
}

/// The top-level conjuncts of `f`: `a & (b & c)` gives `a`, `b`, `c`.
fn conjuncts<'a>(f: &'a Formula, out: &mut Vec<&'a Formula>) {
    if let Formula::And(x, y) = f {
        conjuncts(x, out);
        conjuncts(y, out);
    } else {
        out.push(f);
    }
}

/// The config atoms: param atoms and group atoms, sorted by name.
fn config_atoms(atoms: &Atoms) -> Vec<String> {
    let mut set: BTreeSet<String> = atoms.params.iter().map(|(a, _)| a.clone()).collect();
    set.extend(atoms.groups.iter().flatten().cloned());
    set.into_iter().collect()
}

/// The top-level conjuncts of the clauses that mention only config atoms (and at least one):
/// the ones that define the allowed configs (see [`space`]).
fn space_conjuncts<'a>(clauses: &'a [Clause], names: &[String]) -> Vec<&'a Formula> {
    let mut all = Vec::new();
    for c in clauses {
        conjuncts(&c.formula, &mut all);
    }
    all.into_iter()
        .filter(|f| {
            let a = atoms_of(f);
            !a.is_empty() && a.iter().all(|n| names.contains(n))
        })
        .collect()
}

/// The configs the clauses allow, or why they cannot be listed (too many config atoms).
///
/// A config assigns every config atom (lexicographic order, false before true, the first name
/// the most significant), with exactly one true atom per group. It is kept iff every top-level
/// `&` conjunct of every loaded clause that mentions only config atoms (and at least one) is
/// true under it. Only top-level conjuncts define the space: a constraint on params alone that
/// sits inside `|` or `->` does not shrink it, and shows later as a contradiction under the
/// configs it fails to exclude, which is the loud side. The space is never "the configs where
/// everything is satisfiable".
fn space(atoms: &Atoms, clauses: &[Clause]) -> Result<Vec<Assignment>, String> {
    let names = config_atoms(atoms);
    if names.is_empty() {
        return Ok(vec![Assignment::new()]);
    }
    if names.len() > MAX_CONFIG_ATOMS {
        return Err(format!(
            "{} config atoms (params and groups) are more than the {MAX_CONFIG_ATOMS} that are enumerated",
            names.len()
        ));
    }
    let own = space_conjuncts(clauses, &names);
    let n = names.len();
    let mut out = Vec::new();
    for bits in 0..(1u32 << n) {
        let a: Assignment = names
            .iter()
            .enumerate()
            .map(|(i, name)| (name.clone(), (bits >> (n - 1 - i)) & 1 == 1))
            .collect();
        let one_per_group = atoms
            .groups
            .iter()
            .all(|g| g.iter().filter(|m| a.get(*m) == Some(&true)).count() == 1);
        if one_per_group && own.iter().all(|f| eval(f, &a) == Ok(true)) {
            out.push(a);
        }
    }
    Ok(out)
}

fn atoms_of(f: &Formula) -> BTreeSet<String> {
    atoms(f)
}

/// The configs of the params the clauses allow (see [`space`]); empty when there are none or
/// when there are too many config atoms to list them.
#[must_use]
pub fn configs(atoms: &Atoms, clauses: &[Clause]) -> Vec<Assignment> {
    space(atoms, clauses).unwrap_or_default()
}

/// One formula per group saying exactly one of its atoms is true.
fn background(atoms: &Atoms) -> Vec<Formula> {
    let atom = |n: &str| Formula::Atom(n.to_string());
    let mut out = Vec::new();
    for g in &atoms.groups {
        let mut names: Vec<&String> = Vec::new();
        for n in g {
            if !names.contains(&n) {
                names.push(n);
            }
        }
        let mut parts: Vec<Formula> = Vec::new();
        let some = names
            .iter()
            .map(|n| atom(n))
            .reduce(|x, y| Formula::Or(Box::new(x), Box::new(y)));
        parts.extend(some);
        for (i, a) in names.iter().enumerate() {
            for b in &names[i + 1..] {
                parts.push(Formula::Not(Box::new(Formula::And(
                    Box::new(atom(a)),
                    Box::new(atom(b)),
                ))));
            }
        }
        if let Some(f) = parts
            .into_iter()
            .reduce(|x, y| Formula::And(Box::new(x), Box::new(y)))
        {
            out.push(f);
        }
    }
    out
}

fn render_config(a: &Assignment) -> String {
    if a.is_empty() {
        return "no params".to_string();
    }
    a.iter()
        .map(|(n, v)| format!("{n}={v}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn quoted(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("`{n}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Re-checks "`fs` has no model under `fixed`" by enumerating the free atoms. `None`: the
/// enumeration found a model (the solver is wrong). `Some(suffix)`: nothing found; the suffix is
/// empty, or says the check was too big to enumerate.
fn unsat_confirmed(fs: &[Formula], fixed: &Assignment) -> Option<String> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    for f in fs {
        names.extend(atoms(f));
    }
    let free: Vec<String> = names
        .into_iter()
        .filter(|n| !fixed.contains_key(n))
        .collect();
    if free.len() > MAX_ENUM {
        return Some(format!(
            " (not confirmed by enumeration: {} free atoms)",
            free.len()
        ));
    }
    // Fixed atoms first (the prefix), then the free ones; the proven search extends the prefix.
    let order: Vec<&String> = fixed.keys().chain(free.iter()).collect();
    let index: BTreeMap<String, usize> = order
        .iter()
        .enumerate()
        .map(|(i, n)| ((*n).clone(), i))
        .collect();
    let Ok(vs) = fs
        .iter()
        .map(|f| indexed(f, &index))
        .collect::<Result<Vec<_>, _>>()
    else {
        return Some(" (not confirmed by enumeration: an atom has no position)".to_string());
    };
    let mut prefix: Vec<bool> = fixed.values().copied().collect();
    if exists_model(&vs, &mut prefix, order.len()) {
        None
    } else {
        Some(String::new())
    }
}

fn clauses_of(cfg: &Value, key: &str) -> (Atoms, Vec<Clause>, Vec<Clause>) {
    let atoms = declared(cfg);
    let all = read_clauses(cfg).0;
    let own = all.iter().filter(|c| c.category == key).cloned().collect();
    (atoms, all, own)
}

/// What makes one clause vacuous: it is a tautology (constrains nothing) or unsatisfiable by
/// itself, judged with the groups as background and no param fixed. Empty when it is neither.
#[must_use]
pub fn vacuity(atoms: &Atoms, c: &Clause) -> Vec<String> {
    let bg = background(atoms);
    let mut out = Vec::new();
    let rule = &c.rule;
    let none = Assignment::new();
    let mut neg = bg.clone();
    neg.push(Formula::Not(Box::new(c.formula.clone())));
    if solve(&neg, &none).is_none() {
        match unsat_confirmed(&neg, &none) {
            Some(s) => out.push(format!(
                "`{rule}`: the clause is a tautology (true in every world), so it constrains nothing{s}"
            )),
            None => out.push(format!(
                "solver disagrees with enumeration: the negation of `{rule}` has a model"
            )),
        }
    }
    let mut pos = bg;
    pos.push(c.formula.clone());
    if solve(&pos, &none).is_none() {
        match unsat_confirmed(&pos, &none) {
            Some(s) => out.push(format!(
                "`{rule}`: the clause is unsatisfiable by itself (false in every world){s}"
            )),
            None => out.push(format!(
                "solver disagrees with enumeration: `{rule}` has a model"
            )),
        }
    }
    out
}

/// Clauses that constrain nothing or can never hold: tautologies and unsatisfiable clauses,
/// each judged alone (see [`vacuity`]).
#[must_use]
pub fn non_vacuous(cfg: &Value, key: &str) -> Vec<String> {
    let (atoms, _, own) = clauses_of(cfg, key);
    own.iter().flat_map(|c| vacuity(&atoms, c)).collect()
}

/// For every config, whether `rules` hold together; the contradictions found, grouped by the
/// rules involved (in order of first appearance) with the configs they happen in.
fn contradictions(rules: &[(String, Formula)], space: &[Assignment]) -> Vec<String> {
    let formulas: Vec<Formula> = rules.iter().map(|(_, f)| f.clone()).collect();
    let mut out = Vec::new();
    let mut groups: Vec<(Vec<String>, Vec<String>, String)> = Vec::new();
    for cfg in space {
        let at = render_config(cfg);
        if let Some(model) = solve(&formulas, cfg) {
            for (n, f) in rules {
                if eval(f, &model) != Ok(true) {
                    out.push(format!(
                        "solver model fails the evaluator for `{n}` (config {at})"
                    ));
                }
            }
            continue;
        }
        let Some(suffix) = unsat_confirmed(&formulas, cfg) else {
            out.push(format!(
                "solver disagrees with enumeration: the rules have a model (config {at})"
            ));
            continue;
        };
        let names: Vec<String> = conflict(rules, cfg).into_iter().map(String::from).collect();
        if let Some(g) = groups.iter_mut().find(|g| g.0 == names) {
            g.1.push(at);
        } else {
            groups.push((names, vec![at], suffix));
        }
    }
    for (names, at, suffix) in groups {
        out.push(format!(
            "contradiction between {} (configs: {}){suffix}",
            quoted(&names),
            at.join("; ")
        ));
    }
    out
}

fn named(clauses: &[Clause], with_category: bool) -> Vec<(String, Formula)> {
    clauses
        .iter()
        .map(|c| {
            let n = if with_category {
                format!("{}/{}", c.category, c.rule)
            } else {
                c.rule.clone()
            };
            (n, c.formula.clone())
        })
        .collect()
}

/// The clauses of category `key` cannot all hold in some allowed config of the params.
#[must_use]
pub fn category_consistent(cfg: &Value, key: &str) -> Vec<String> {
    let (atoms, all, own) = clauses_of(cfg, key);
    if own.is_empty() {
        return Vec::new();
    }
    match space(&atoms, &all) {
        Err(e) => vec![format!("not checked: {e}")],
        Ok(s) if s.is_empty() => vec![
            "not checked: no config of the params is allowed (see union-consistent)".to_string(),
        ],
        Ok(s) => contradictions(&named(&own, false), &s),
    }
}

/// All the clauses of every category cannot hold together in some allowed config; or no config
/// is allowed at all. Errors only (see [`warnings`] for the rest).
#[must_use]
pub fn union_consistent(cfg: &Value) -> Vec<String> {
    let atoms = declared(cfg);
    let all = read_clauses(cfg).0;
    if all.is_empty() {
        return Vec::new();
    }
    let s = match space(&atoms, &all) {
        Ok(s) => s,
        Err(e) => return vec![format!("not checked: {e}")],
    };
    if !s.is_empty() {
        return contradictions(&named(&all, true), &s);
    }
    // No config: find the clauses whose param-only conjuncts exclude every config.
    let names = config_atoms(&atoms);
    let mut own: Vec<(String, Formula)> = Vec::new();
    for c in &all {
        let mut cs = Vec::new();
        conjuncts(&c.formula, &mut cs);
        let mine = cs
            .into_iter()
            .filter(|f| {
                let a = atoms_of(f);
                !a.is_empty() && a.iter().all(|n| names.contains(n))
            })
            .cloned()
            .reduce(|x, y| Formula::And(Box::new(x), Box::new(y)));
        if let Some(f) = mine {
            own.push((format!("{}/{}", c.category, c.rule), f));
        }
    }
    let mut fs: Vec<Formula> = own.iter().map(|(_, f)| f.clone()).collect();
    fs.extend(background(&atoms));
    let none = Assignment::new();
    let what = match conflict(&own, &none)
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>()
    {
        v if v.is_empty() => "the atom groups and the clauses".to_string(),
        v => format!("contradiction between {}", quoted(&v)),
    };
    let suffix = match unsat_confirmed(&fs, &none) {
        Some(s) => s,
        None => {
            return vec![
                "solver disagrees with enumeration: the params-only clauses have a model"
                    .to_string(),
            ]
        }
    };
    vec![format!(
        "no config of the params satisfies the clauses that only mention params: {what}{suffix}"
    )]
}

/// How many rules have a loaded clause, how many are discharged by the union check, and how many
/// rules AGENTS.md has.
#[must_use]
pub fn coverage(cfg: &Value) -> (usize, usize, usize) {
    (
        read_clauses(cfg).0.len(),
        discharged(cfg).len(),
        crate::fantastic::rules(cfg).len(),
    )
}

/// The hash of the text the rule `rule` of `category` has now; None when the rule is gone.
fn current_hash(cfg: &Value, category: &'static str, rule: &str) -> Option<String> {
    crate::fantastic::get(cfg, category)
        .rules
        .into_iter()
        .find(|r| r.name == rule)
        .map(|r| text_hash(r.text))
}

/// The rule text changed since the clause was written (its stored hash is not the hash now).
#[must_use]
pub fn is_stale(cfg: &Value, c: &Clause) -> bool {
    current_hash(cfg, c.category, &c.rule).is_some_and(|now| now != c.text_hash)
}

/// The same for a rule discharged by the union check.
#[must_use]
pub fn is_stale_mark(cfg: &Value, d: &Discharged) -> bool {
    current_hash(cfg, d.category, &d.rule).is_some_and(|now| now != d.text_hash)
}

/// The rules of category `key` with no formal clause and no union mark (prose only): a new rule
/// must come with its clause in the same change.
#[must_use]
pub fn uncovered(cfg: &Value, key: &str) -> Vec<String> {
    let have: BTreeSet<String> = read_clauses(cfg)
        .0
        .into_iter()
        .filter(|c| c.category == key)
        .map(|c| c.rule)
        .chain(
            discharged(cfg)
                .into_iter()
                .filter(|d| d.category == key)
                .map(|d| d.rule),
        )
        .collect();
    let Some(key) = crate::fantastic::CATEGORIES.into_iter().find(|c| *c == key) else {
        return Vec::new();
    };
    crate::fantastic::get(cfg, key)
        .rules
        .into_iter()
        .filter(|r| !have.contains(r.name))
        .map(|r| {
            format!(
                "`{}` has no formal clause nor union mark (prose only)",
                r.name
            )
        })
        .collect()
}

/// The clauses and union marks of category `key` whose rule text changed since they were
/// written.
#[must_use]
pub fn stale(cfg: &Value, key: &str) -> Vec<String> {
    let all = read_clauses(cfg).0;
    let marks = discharged(cfg);
    let stored = all
        .iter()
        .map(|c| (c.category, &c.rule, &c.text_hash))
        .chain(marks.iter().map(|d| (d.category, &d.rule, &d.text_hash)));
    let mut out = Vec::new();
    for (category, rule, hash) in stored.filter(|(c, _, _)| *c == key) {
        if let Some(now) = current_hash(cfg, category, rule).filter(|now| now != hash) {
            out.push(format!(
                "{}.formal.`{rule}` [clause-stale]: the rule text changed since the clause was written (text_hash {hash}, now {now}); review the clause, then store the new hash",
                crate::fantastic::path_of(category),
            ));
        }
    }
    out
}

/// What is odd but not wrong, in a fixed order: params forced by the clauses, current params
/// outside the allowed configs, unused atoms, and a union check that adds nothing over the
/// category checks.
#[must_use]
pub fn warnings(cfg: &Value) -> Vec<String> {
    let atoms = declared(cfg);
    let all = read_clauses(cfg).0;
    let mut out = Vec::new();
    let space = space(&atoms, &all).unwrap_or_default();
    if !space.is_empty() {
        for (a, path) in &atoms.params {
            let first = space[0][a];
            if space.iter().all(|c| c[a] == first) {
                out.push(format!(
                    "param atom `{a}` ({path}) is forced to {first} by the clauses: no allowed config sets it to {}",
                    !first
                ));
            }
        }
        let mut now: Vec<(&String, bool)> = atoms
            .params
            .iter()
            .filter_map(|(a, p)| {
                crate::lookup(cfg, p)
                    .and_then(Value::as_bool)
                    .map(|v| (a, v))
            })
            .collect();
        now.sort();
        if !now.is_empty() && !space.iter().any(|c| now.iter().all(|(a, v)| c[*a] == *v)) {
            let shown: Vec<String> = now.iter().map(|(a, v)| format!("{a}={v}")).collect();
            out.push(format!(
                "the params set now ({}) are outside the configs the clauses allow",
                shown.join(", ")
            ));
        }
    }
    let used: BTreeSet<String> = all.iter().flat_map(|c| atoms_of(&c.formula)).collect();
    for n in atoms.names.iter().filter(|n| !used.contains(*n)) {
        out.push(format!(
            "atom `{n}` is declared in {ATOMS_PATH} but no clause uses it"
        ));
    }
    let categories: BTreeSet<&str> = all.iter().map(|c| c.category).collect();
    if categories.len() >= 2
        && union_consistent(cfg).is_empty()
        && !union_adds_something(&atoms, &all)
    {
        out.push("union-consistent adds nothing beyond the category checks: no atom outside the params is shared by the clauses of two categories".to_string());
    }
    out
}

/// Whether some atom that is not a param atom (its group mates counted) appears in the clauses
/// of two or more categories: then the union check can find what the category checks miss.
pub fn union_adds_something(atoms: &Atoms, all: &[Clause]) -> bool {
    let is_param = |n: &String| atoms.params.iter().any(|(a, _)| a == n);
    let mut seen: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for c in all {
        for n in atoms_of(&c.formula) {
            let mut family = vec![n.clone()];
            if let Some(g) = atoms.groups.iter().find(|g| g.contains(&n)) {
                family.extend(g.iter().cloned());
            }
            for m in family {
                if !is_param(&m) {
                    seen.entry(m).or_default().insert(c.category);
                }
            }
        }
    }
    seen.values().any(|cats| cats.len() >= 2)
}

// ---------- the Lean certificate ----------

/// Where the atoms of a Lean term are read from: a `prefix` (`w.` for a field of the world `w`,
/// empty for a bound variable named as the atom) and the atoms `fixed` to a constant.
struct Env<'a> {
    prefix: &'a str,
    fixed: &'a Assignment,
}

static NOTHING_FIXED: Assignment = BTreeMap::new();

impl Env<'static> {
    fn world() -> Self {
        Env {
            prefix: "w.",
            fixed: &NOTHING_FIXED,
        }
    }

    fn bound() -> Self {
        Env {
            prefix: "",
            fixed: &NOTHING_FIXED,
        }
    }
}

/// A formula as a Lean `Bool` term over `env`.
fn lean_term(f: &Formula, env: &Env) -> String {
    let t = |x: &Formula| lean_term(x, env);
    match f {
        Formula::Atom(n) => env
            .fixed
            .get(n)
            .map_or_else(|| format!("{}«{n}»", env.prefix), ToString::to_string),
        Formula::Const(b) => b.to_string(),
        Formula::Not(x) => format!("!({})", t(x)),
        Formula::And(x, y) => format!("({} && {})", t(x), t(y)),
        Formula::Or(x, y) => format!("({} || {})", t(x), t(y)),
        Formula::Implies(x, y) => format!("(!({}) || {})", t(x), t(y)),
        Formula::Iff(x, y) => format!("({} == {})", t(x), t(y)),
    }
}

/// Most atoms a Lean theorem that a set of formulas is unsatisfiable is written for (2^12 cases
/// for `decide`); above it, a comment says it is not certified.
const MAX_LEAN_UNSAT: usize = 12;

/// A Lean theorem that `fs` cannot all hold, with the atoms in `fixed` as constants: for every
/// value of the other atoms (and of the members of the groups they belong to) the conjunction
/// is `false`, with the exactly-one constraint of each group that has a binder. Proved by
/// `decide` in the kernel, without axioms. A comment instead when there are more than
/// [`MAX_LEAN_UNSAT`] free atoms. Pure; the caller says why `fs` has no model.
fn unsat_theorem(name: &str, fs: &[Formula], fixed: &Assignment, groups: &[Vec<String>]) -> String {
    let mut vars: BTreeSet<String> = BTreeSet::new();
    for f in fs {
        vars.extend(atoms(f));
    }
    vars.retain(|v| !fixed.contains_key(v));
    let mut extra: Vec<&Vec<String>> = Vec::new();
    for g in groups.iter().filter(|g| g.iter().any(|m| vars.contains(m))) {
        extra.push(g);
    }
    for g in &extra {
        vars.extend(g.iter().filter(|m| !fixed.contains_key(*m)).cloned());
    }
    if vars.len() > MAX_LEAN_UNSAT {
        return format!(
            "-- {name}: not certified in Lean (more than {MAX_LEAN_UNSAT} atoms; needs a DRAT/LRAT certificate)\n"
        );
    }
    let env = Env { prefix: "", fixed };
    let mut parts: Vec<String> = fs.iter().map(|f| lean_term(f, &env)).collect();
    for g in extra {
        let sum: Vec<String> = g
            .iter()
            .map(|m| lean_term(&Formula::Atom(m.clone()), &env))
            .map(|t| format!("({t}).toNat"))
            .collect();
        parts.push(format!("({} == 1)", sum.join(" + ")));
    }
    let body = parts.join(" && ");
    if vars.is_empty() {
        format!("theorem «{name}» : ({body}) = false := by decide\n")
    } else {
        let names: Vec<String> = vars.into_iter().collect();
        format!(
            "theorem «{name}» : ∀ {}, ({body}) = false := by decide\n",
            binders(&names)
        )
    }
}

/// For a scope's config `cfg_a` that has no model: one theorem that a minimal set of its rules
/// cannot hold together there (a comment when it has more than [`MAX_LEAN_UNSAT`] atoms).
fn contradiction_theorem(
    out: &mut String,
    scope: &str,
    own: &[&Clause],
    atoms: &Atoms,
    cfg_a: &Assignment,
) {
    let rules: Vec<(String, Formula)> = own
        .iter()
        .map(|c| {
            let n = if scope == "all" {
                format!("{}/{}", c.category, c.rule)
            } else {
                c.rule.clone()
            };
            (n, c.formula.clone())
        })
        .collect();
    let core = conflict(&rules, cfg_a);
    if core.is_empty() {
        out.push_str(&format!(
            "-- {scope} (config {}): no model and no conflicting rules found; nothing certified\n",
            render_config(cfg_a)
        ));
        return;
    }
    let fs: Vec<Formula> = rules
        .iter()
        .filter(|(n, _)| core.contains(&n.as_str()))
        .map(|(_, f)| f.clone())
        .collect();
    let name = format!(
        "{scope}/contradiction {} (config {})",
        core.join(" & "),
        render_config(cfg_a)
    );
    out.push_str(&unsat_theorem(&name, &fs, cfg_a, &atoms.groups));
}

/// How many theorems and comments in `lean` certify a contradiction (a conflicting set of rules,
/// a clause that is never true or never false, or no allowed config at all): the theorems only.
#[must_use]
pub fn certified_contradictions(lean: &str) -> usize {
    lean.lines()
        .filter(|l| l.starts_with("theorem «"))
        .filter(|l| {
            l.contains("/contradiction ")
                || l.contains("/never true»")
                || l.contains("/never false»")
                || l.starts_with("theorem «no allowed config»")
        })
        .count()
}

/// The model completed with `false` for every declared atom it leaves out.
fn complete(atoms: &Atoms, model: &Assignment) -> Assignment {
    let mut a: Assignment = atoms.names.iter().map(|n| (n.clone(), false)).collect();
    a.extend(model.iter().map(|(n, v)| (n.clone(), *v)));
    a
}

/// A `World` literal of a complete assignment.
fn lean_world(a: &Assignment) -> String {
    let fields: Vec<String> = a.iter().map(|(n, v)| format!("«{n}» := {v}")).collect();
    format!("{{ {} }}", fields.join(", "))
}

/// A Lean theorem that `expr` of the world `model` is `want`, proved by `decide`; a comment
/// instead when the evaluator does not confirm the model (never an unchecked theorem).
fn witness(
    out: &mut String,
    name: &str,
    fs: &[&Formula],
    atoms: &Atoms,
    model: &Assignment,
    want: bool,
    expr: &str,
) {
    let full = complete(atoms, model);
    let all = fs.iter().all(|f| eval(f, &full) == Ok(true));
    let none = fs.iter().all(|f| eval(f, &full) == Ok(false));
    if (want && !all) || (!want && !none) {
        out.push_str(&format!(
            "-- {name}: the solver model fails the evaluator; nothing certified\n"
        ));
        return;
    }
    out.push_str(&format!(
        "theorem «{name}» : {expr} {} = {want} := by decide\n",
        lean_world(&full)
    ));
}

/// Most config atoms a `∀` over every config is generated for (2^8 cases for `decide`).
const MAX_LEAN_FORALL: usize = 8;

/// `def allowed`: whether the config atoms (the binders) are an allowed config. It is written by
/// the same rule as [`space`] (the config-only top-level conjuncts of the clauses and exactly
/// one true atom per group), so a wrong definition of the space would not be caught by Lean.
fn lean_allowed(atoms: &Atoms, clauses: &[Clause], names: &[String]) -> String {
    let mut parts: Vec<String> = space_conjuncts(clauses, names)
        .into_iter()
        .map(|f| lean_term(f, &Env::bound()))
        .collect();
    for g in &atoms.groups {
        let sum: Vec<String> = g.iter().map(|m| format!("«{m}».toNat")).collect();
        parts.push(format!("({} == 1)", sum.join(" + ")));
    }
    let body = if parts.is_empty() {
        "true".to_string()
    } else {
        parts.join(" && ")
    };
    format!("def allowed ({}) : Bool := {body}\n\n", binders(names))
}

fn binders(names: &[String]) -> String {
    let b: Vec<String> = names.iter().map(|n| format!("«{n}»")).collect();
    format!("{} : Bool", b.join(" "))
}

/// For one scope, a witness function over the config atoms (one `match` arm per allowed config,
/// from the solver and checked by [`eval`], and an arm of all `false` for the rest) and one
/// theorem, proved by `decide`, that for every allowed config the clauses of the scope hold in
/// the witness world. A config without a model, or a model the evaluator rejects, writes a
/// comment and no theorem for the scope.
fn forall_section(
    out: &mut String,
    scope: &str,
    own: &[&Clause],
    atoms: &Atoms,
    space: &[Assignment],
    names: &[String],
) {
    let fs: Vec<Formula> = own.iter().map(|c| c.formula.clone()).collect();
    let mut arms: Vec<Assignment> = Vec::new();
    let mut certified = true;
    for cfg_a in space {
        let Some(m) = solve(&fs, cfg_a) else {
            contradiction_theorem(out, scope, own, atoms, cfg_a);
            certified = false;
            continue;
        };
        let full = complete(atoms, &m);
        if !fs.iter().all(|f| eval(f, &full) == Ok(true)) {
            out.push_str(&format!(
                "-- {scope} (config {}): the solver model fails the evaluator; nothing certified\n",
                render_config(cfg_a)
            ));
            certified = false;
            continue;
        }
        arms.push(full);
    }
    if !certified {
        return;
    }
    let wit = format!("«wit/{scope}»");
    if names.is_empty() {
        out.push_str(&format!("def {wit} : World := {}\n", lean_world(&arms[0])));
    } else {
        let args: Vec<String> = names.iter().map(|n| format!("«{n}»")).collect();
        out.push_str(&format!(
            "def {wit} ({}) : World :=\n  match {} with\n",
            binders(names),
            args.join(", ")
        ));
        for full in &arms {
            let pat: Vec<String> = names.iter().map(|n| full[n].to_string()).collect();
            out.push_str(&format!("  | {} => {}\n", pat.join(", "), lean_world(full)));
        }
        if arms.len() < 1usize << names.len() {
            let rest = vec!["_"; names.len()].join(", ");
            let none = complete(atoms, &Assignment::new());
            out.push_str(&format!("  | {rest} => {}\n", lean_world(&none)));
        }
    }
    let mut body: Vec<String> = names
        .iter()
        .map(|n| format!("(w.«{n}» == «{n}»)"))
        .collect();
    body.extend(
        own.iter()
            .map(|c| format!("«{}».«{}» w", c.category, c.rule)),
    );
    let f = format!("(fun (w : World) => {})", body.join(" && "));
    if names.is_empty() {
        out.push_str(&format!(
            "theorem «{scope}/every allowed config» : {f} {wit} = true := by decide\n\n"
        ));
    } else {
        out.push_str(&format!(
            "theorem «{scope}/every allowed config» : ∀ {}, allowed {} = true → {f} ({wit} {}) = true := by decide\n\n",
            binders(names),
            args_of(names),
            args_of(names)
        ));
    }
}

fn args_of(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("«{n}»"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A theorem that the params now (their booleans in `params.yaml`) are an allowed config, or a
/// comment saying why there is none.
fn params_now(
    out: &mut String,
    cfg: &Value,
    atoms: &Atoms,
    space: &[Assignment],
    names: &[String],
) {
    let mut now = Assignment::new();
    for (a, path) in &atoms.params {
        if let Some(v) = crate::lookup(cfg, path).and_then(Value::as_bool) {
            now.insert(a.clone(), v);
        }
    }
    if names.iter().any(|n| !now.contains_key(n)) {
        out.push_str(
            "-- params now: some config atoms have no boolean in the params; not checked\n",
        );
    } else if !space.contains(&now) {
        out.push_str(&format!(
            "-- params now ({}) are not an allowed config; not certified\n",
            render_config(&now)
        ));
    } else {
        let vals: Vec<String> = names.iter().map(|n| now[n].to_string()).collect();
        out.push_str(&format!(
            "theorem «params now are allowed» : allowed {} = true := by decide\n",
            vals.join(" ")
        ));
    }
}

/// One theorem per allowed config: a world where the clauses of the scope hold (the fallback
/// when there are too many config atoms for a `∀`).
fn per_config(out: &mut String, scope: &str, own: &[&Clause], atoms: &Atoms, space: &[Assignment]) {
    let fs: Vec<Formula> = own.iter().map(|c| c.formula.clone()).collect();
    let refs: Vec<&Formula> = own.iter().map(|c| &c.formula).collect();
    let body = own
        .iter()
        .map(|c| format!("«{}».«{}» w", c.category, c.rule))
        .collect::<Vec<_>>()
        .join(" && ");
    let expr = format!("(fun (w : World) => {body})");
    for cfg_a in space {
        let name = format!("{scope}/config {}", render_config(cfg_a));
        match solve(&fs, cfg_a) {
            Some(m) => witness(out, &name, &refs, atoms, &m, true, &expr),
            None => contradiction_theorem(out, scope, own, atoms, cfg_a),
        }
    }
}

/// The notations Lean reads a formula text with: `⇒` right associative below `||`, `⇔` left
/// associative below `⇒`, the same as the grammar of [`parse`].
const LEAN_NOTATION: &str = "def «imp» (a b : Bool) : Bool := !a || b\ndef «iffb» (a b : Bool) : Bool := a == b\ninfixr:25 \" ⇒ \" => «imp»\ninfixl:20 \" ⇔ \" => «iffb»\n\n";

/// A formula text as Lean reads it with [`LEAN_NOTATION`]: plain replacements, in this order,
/// of `<->`, `->`, `&` and `|`; the atoms stay bare names.
#[must_use]
pub fn lean_text(src: &str) -> String {
    src.replace("<->", " ⇔ ")
        .replace("->", " ⇒ ")
        .replace('&', " && ")
        .replace('|', " || ")
}

/// For a clause: a theorem that the formula text, re-read by Lean, equals the Lean term that our
/// parser and `lean_term` produced (`«cat».«rule»`), for every value of its atoms. This checks
/// the translation of each clause, not the parser in general.
fn parsed_theorem(out: &mut String, c: &Clause, atoms: &Atoms) {
    let name = format!("{}/{}/parsed", c.category, c.rule);
    let vars: Vec<String> = crate::formal::atoms(&c.formula).into_iter().collect();
    if vars.len() > MAX_LEAN_UNSAT {
        out.push_str(&format!(
            "-- {name}: not cross-checked (more than {MAX_LEAN_UNSAT} atoms)\n"
        ));
        return;
    }
    let world: Assignment = atoms.names.iter().map(|n| (n.clone(), false)).collect();
    let fields: Vec<String> = world
        .keys()
        .map(|n| {
            if vars.contains(n) {
                format!("«{n}» := «{n}»")
            } else {
                format!("«{n}» := false")
            }
        })
        .collect();
    let forall = if vars.is_empty() {
        String::new()
    } else {
        format!("∀ {}, ", binders(&vars))
    };
    out.push_str(&format!(
        "theorem «{name}» : {forall}({}) = «{}».«{}» {{ {} }} := by decide\n",
        lean_text(&c.source),
        c.category,
        c.rule,
        fields.join(", ")
    ));
}

/// How many clause parses the Lean text cross-checks (its `/parsed` theorems).
#[must_use]
pub fn parse_checks(lean: &str) -> usize {
    lean.lines()
        .filter(|l| l.starts_with("theorem «") && l.contains("/parsed»"))
        .count()
}

/// The Lean text of the formalization, from the clauses and atoms of the memory: a `World` with
/// one `Bool` per declared atom, each clause as a function of it, and theorems proved by `decide`
/// that name a world where each clause holds and one where it fails, and, per scope (each
/// category and all of them), one theorem that for every allowed config of the params
/// (a `∀` over the config atoms, up to [`MAX_LEAN_FORALL`]) the clauses hold together in a
/// witness world; above that limit, one theorem per allowed config. Every model is checked by
/// [`eval`] before it is written. Where there is no model, a theorem says why: a minimal set of
/// conflicting rules (or a clause that is a tautology or unsatisfiable, or no allowed config)
/// has no model, proved by `decide` over its free atoms, without axioms (above
/// [`MAX_LEAN_UNSAT`] atoms, a comment: that needs a DRAT/LRAT certificate). Limit: `allowed` is generated by
/// the same rule as the Rust space of configs, so a wrong definition of that space would not be
/// caught by Lean. Pure and deterministic: the same memory gives the same text.
#[must_use]
pub fn lean(cfg: &Value) -> String {
    let (clauses, _) = read_clauses(cfg);
    let atoms = declared(cfg);
    let mut out = String::from(
        "-- generated by pla-build from memory.json; do not edit\n\
         -- each model below was checked by the Rust evaluator before it was written\n\
         namespace Plalast\n\nstructure World where\n",
    );
    for n in &atoms.names {
        out.push_str(&format!("  «{n}» : Bool\n"));
    }
    out.push('\n');
    for key in crate::fantastic::CATEGORIES {
        let own: Vec<&Clause> = clauses.iter().filter(|c| c.category == key).collect();
        if own.is_empty() {
            continue;
        }
        out.push_str(&format!("namespace «{key}»\n"));
        for c in own {
            out.push_str(&format!(
                "-- text_hash {}\ndef «{}» (w : World) : Bool := {}\n",
                c.text_hash,
                c.rule,
                lean_term(&c.formula, &Env::world())
            ));
        }
        out.push_str(&format!("end «{key}»\n\n"));
    }
    out.push_str(LEAN_NOTATION);
    for c in &clauses {
        parsed_theorem(&mut out, c, &atoms);
    }
    let bg = background(&atoms);
    for c in &clauses {
        let (key, rule) = (c.category, &c.rule);
        let def = format!("«{key}».«{rule}»");
        for (want, tag) in [(true, "sat"), (false, "falsified")] {
            let mut fs = bg.clone();
            fs.push(if want {
                c.formula.clone()
            } else {
                Formula::Not(Box::new(c.formula.clone()))
            });
            let name = format!("{key}/{rule}/{tag}");
            match solve(&fs, &Assignment::new()) {
                Some(m) => witness(&mut out, &name, &[&c.formula], &atoms, &m, want, &def),
                None => {
                    let (tag, f) = if want {
                        ("never true", c.formula.clone())
                    } else {
                        ("never false", Formula::Not(Box::new(c.formula.clone())))
                    };
                    let name = format!("{key}/{rule}/{tag}");
                    out.push_str(&unsat_theorem(
                        &name,
                        &[f],
                        &Assignment::new(),
                        &atoms.groups,
                    ));
                }
            }
        }
    }
    out.push('\n');
    let space = configs(&atoms, &clauses);
    let mut scopes: Vec<(String, Vec<&Clause>)> = crate::fantastic::CATEGORIES
        .into_iter()
        .map(|k| {
            (
                k.to_string(),
                clauses.iter().filter(|c| c.category == k).collect(),
            )
        })
        .filter(|(_, v): &(String, Vec<&Clause>)| !v.is_empty())
        .collect();
    if clauses.len() > 1 {
        scopes.push(("all".to_string(), clauses.iter().collect()));
    }
    let names = config_atoms(&atoms);
    let forall = !space.is_empty() && names.len() <= MAX_LEAN_FORALL;
    if forall && !names.is_empty() {
        out.push_str(&lean_allowed(&atoms, &clauses, &names));
    }
    if !space.is_empty() && !forall {
        out.push_str(&format!(
            "-- more than {MAX_LEAN_FORALL} config atoms: certified per config, not for all\n"
        ));
    }
    if space.is_empty() && !names.is_empty() && names.len() <= MAX_LEAN_FORALL {
        out.push_str(&lean_allowed(&atoms, &clauses, &names));
        out.push_str(&format!(
            "theorem «no allowed config» : ∀ {}, allowed {} = false := by decide\n\n",
            binders(&names),
            args_of(&names)
        ));
    }
    let none_allowed = space.is_empty() && !names.is_empty() && names.len() <= MAX_LEAN_FORALL;
    for (scope, own) in &scopes {
        if space.is_empty() {
            let why = if none_allowed {
                "see «no allowed config»"
            } else {
                "no allowed config listed; nothing certified"
            };
            out.push_str(&format!("-- {scope}: {why}\n"));
        } else if forall {
            if scope == "all" {
                for d in discharged(cfg) {
                    out.push_str(&format!(
                        "-- {} ({}): discharged by «all/every allowed config» below\n",
                        d.rule, d.category
                    ));
                }
            }
            forall_section(&mut out, scope, own, &atoms, &space, &names);
        } else {
            per_config(&mut out, scope, own, &atoms, &space);
        }
    }
    if forall && !names.is_empty() {
        params_now(&mut out, cfg, &atoms, &space, &names);
    }
    out.push_str("\nend Plalast\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_assignments(names: &[&str]) -> Vec<Assignment> {
        (0..1u32 << names.len())
            .map(|bits| {
                names
                    .iter()
                    .enumerate()
                    .map(|(i, n)| ((*n).to_string(), bits >> i & 1 == 1))
                    .collect()
            })
            .collect()
    }

    fn same(a: &str, b: &str, names: &[&str]) {
        let (fa, fb) = (parse(a).unwrap(), parse(b).unwrap());
        for asg in all_assignments(names) {
            assert_eq!(eval(&fa, &asg), eval(&fb, &asg), "{a} vs {b} at {asg:?}");
        }
    }

    #[test]
    fn parse_precedence() {
        same("a | b & c", "a | (b & c)", &["a", "b", "c"]);
        same("!a & b", "(!a) & b", &["a", "b"]);
        same(
            "a & b -> c | d",
            "(a & b) -> (c | d)",
            &["a", "b", "c", "d"],
        );
        same("a -> b <-> c", "(a -> b) <-> c", &["a", "b", "c"]);
        assert_ne!(parse("a | b & c").unwrap(), parse("(a | b) & c").unwrap());
    }

    #[test]
    fn parse_implies_right_assoc() {
        same("a -> b -> c", "a -> (b -> c)", &["a", "b", "c"]);
        assert_ne!(
            parse("a -> b -> c").unwrap(),
            parse("(a -> b) -> c").unwrap()
        );
    }

    #[test]
    fn parse_errors() {
        for bad in ["a ->", "(a", "a b", "", "a)", "& a", "A", "a <-", "a - b"] {
            assert!(parse(bad).is_err(), "{bad:?} should fail");
        }
        assert_eq!(parse("true").unwrap(), Formula::Const(true));
        assert_eq!(
            parse(" ! false ").unwrap(),
            Formula::Not(Box::new(Formula::Const(false)))
        );
        assert!(parse("a_1 & b2").is_ok());
    }

    #[test]
    fn eval_missing_atom_is_err() {
        let f = parse("a & b").unwrap();
        let mut a = Assignment::new();
        a.insert("a".into(), true);
        assert!(eval(&f, &a).unwrap_err().contains('b'));
        a.insert("b".into(), true);
        assert_eq!(eval(&f, &a), Ok(true));
    }

    #[test]
    fn atoms_collects_names() {
        let f = parse("a & (b | !c) -> a <-> true").unwrap();
        let got: Vec<String> = atoms(&f).into_iter().collect();
        assert_eq!(got, ["a", "b", "c"]);
        assert!(atoms(&parse("true").unwrap()).is_empty());
    }

    fn fs(srcs: &[&str]) -> Vec<Formula> {
        srcs.iter().map(|s| parse(s).unwrap()).collect()
    }

    fn asg(pairs: &[(&str, bool)]) -> Assignment {
        pairs.iter().map(|(n, b)| ((*n).to_string(), *b)).collect()
    }

    #[test]
    fn solve_finds_smallest_model() {
        let m = solve(&fs(&["a -> b"]), &Assignment::new()).unwrap();
        assert_eq!(m, asg(&[("a", false), ("b", false)]));
    }

    #[test]
    fn solve_respects_fixed() {
        let m = solve(&fs(&["a | b"]), &asg(&[("a", false)])).unwrap();
        assert_eq!(m, asg(&[("a", false), ("b", true)]));
        let m = solve(&fs(&["a"]), &asg(&[("z", true)])).unwrap();
        assert_eq!(m, asg(&[("a", true), ("z", true)]));
    }

    #[test]
    fn solve_unsat_is_none() {
        assert!(solve(&fs(&["a", "!a"]), &Assignment::new()).is_none());
        assert!(solve(&fs(&["false"]), &Assignment::new()).is_none());
        assert!(solve(&fs(&["a"]), &asg(&[("a", false)])).is_none());
        assert_eq!(solve(&[], &Assignment::new()), Some(Assignment::new()));
    }

    #[test]
    fn solve_is_deterministic() {
        let f = fs(&["(a | b) & (c <-> !d)", "e -> a & d"]);
        let first = solve(&f, &Assignment::new());
        assert!(first.is_some());
        for _ in 0..100 {
            assert_eq!(solve(&f, &Assignment::new()), first);
        }
    }

    #[test]
    fn model_passes_independent_eval() {
        let f = fs(&[
            "a <-> (b & !c)",
            "(c | d) -> e",
            "!(a & e) | true",
            "x -> (y -> z)",
            "d",
        ]);
        let m = solve(&f, &asg(&[("y", true)])).unwrap();
        for g in &f {
            assert_eq!(eval(g, &m), Ok(true), "{g:?} at {m:?}");
        }
        assert_eq!(m.len(), 8);
    }

    #[test]
    fn conflict_is_minimal() {
        let rules: Vec<(String, Formula)> =
            [("r1", "x"), ("r2", "x -> y"), ("r3", "!y"), ("r4", "z")]
                .iter()
                .map(|(n, s)| ((*n).to_string(), parse(s).unwrap()))
                .collect();
        let none = Assignment::new();
        let got = conflict(&rules, &none);
        assert_eq!(got, ["r1", "r2", "r3"]);
        for skip in &got {
            let rest: Vec<Formula> = rules
                .iter()
                .filter(|(n, _)| n != skip && got.contains(&n.as_str()))
                .map(|(_, f)| f.clone())
                .collect();
            assert!(solve(&rest, &none).is_some(), "without {skip}");
        }
        assert!(conflict(&rules[..2], &none).is_empty());
    }

    #[test]
    fn solve_respects_fixed_after_free_atoms() {
        let got = solve(&fs(&["!z -> a"]), &asg(&[("z", false)]));
        assert_eq!(got, Some(asg(&[("a", true), ("z", false)])));
    }

    #[test]
    fn solve_fixed_alone_unsat() {
        assert!(solve(&fs(&["a"]), &asg(&[("a", false), ("b", true)])).is_none());
    }

    /// A tiny deterministic generator (an LCG), so the test needs no dependency.
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self, n: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % n
        }
    }

    fn random_formula(g: &mut Lcg, names: &[String], depth: u32) -> Formula {
        if depth == 0 || g.next(4) == 0 {
            return if g.next(12) == 0 {
                Formula::Const(g.next(2) == 1)
            } else {
                Formula::Atom(names[g.next(names.len() as u64) as usize].clone())
            };
        }
        let sub = |g: &mut Lcg| Box::new(random_formula(g, names, depth - 1));
        match g.next(5) {
            0 => Formula::Not(sub(g)),
            1 => Formula::And(sub(g), sub(g)),
            2 => Formula::Or(sub(g), sub(g)),
            3 => Formula::Implies(sub(g), sub(g)),
            _ => Formula::Iff(sub(g), sub(g)),
        }
    }

    #[test]
    fn solve_matches_enumeration() {
        let mut g = Lcg(0x5eed);
        for case in 0..200 {
            let n = 3 + g.next(6) as usize;
            let names: Vec<String> = (0..n).map(|i| format!("v{i}")).collect();
            let formulas: Vec<Formula> = (0..1 + g.next(3))
                .map(|_| random_formula(&mut g, &names, 3))
                .collect();
            let mut fixed = Assignment::new();
            for nm in &names {
                if g.next(3) == 0 {
                    fixed.insert(nm.clone(), g.next(2) == 1);
                }
            }
            // Brute force: names are already in order; the first hit in numeric order with the
            // first atom as the most significant bit is the lexicographically smallest.
            let mut expected = None;
            for bits in 0..1u32 << n {
                let m: Assignment = names
                    .iter()
                    .enumerate()
                    .map(|(i, nm)| (nm.clone(), bits >> (n - 1 - i) & 1 == 1))
                    .collect();
                let ok = fixed.iter().all(|(k, v)| m[k] == *v)
                    && formulas.iter().all(|f| eval(f, &m) == Ok(true));
                if ok {
                    expected = Some(m);
                    break;
                }
            }
            let got = solve(&formulas, &fixed);
            // `solve` only knows the atoms that occur; the others are absent from its model.
            let got = got.map(|m| {
                names
                    .iter()
                    .map(|nm| (nm.clone(), m.get(nm).copied().unwrap_or(false)))
                    .collect::<Assignment>()
            });
            assert_eq!(got, expected, "case {case}: {formulas:?} fixed {fixed:?}");
        }
    }

    #[test]
    fn negated_master_arch_clause_has_a_model() {
        let src = "(master_arch -> orchestrator_delegates) & (!master_arch -> main_does_tasks) & !(orchestrator_delegates & main_does_tasks) & (cycle_behavior -> master_arch) & (master_arch & main_uses_git -> user_asked_git) & !subagent_uses_git";
        let f = parse(src).unwrap();
        let negated = Formula::Not(Box::new(f.clone()));
        let m = solve(std::slice::from_ref(&negated), &Assignment::new()).unwrap();
        assert_eq!(eval(&negated, &m), Ok(true));
        let m = solve(std::slice::from_ref(&f), &asg(&[("master_arch", false)])).unwrap();
        assert_eq!(eval(&f, &m), Ok(true));
    }

    // ---------- clauses and atoms in the memory ----------

    use serde_json::{json, Value};

    fn atom(name: &str) -> Value {
        json!({"name": name, "descr_+": "It is on.", "descr_-": "It is not off."})
    }

    fn brain(atoms: Value, formal: Value) -> Value {
        json!({
            "config": {"master_arch": true, "name": "x"},
            "primary": {"agents-md": {
                "atoms": atoms,
                "static_rules": {
                    "items": ["Alpha: first rule. More.", "Beta: second rule."],
                    "formal": formal
                },
                "static_premises": {"items": ["Alpha: other."]},
                "dynamic_premises": {"items": ["Gamma: third."]},
                "good_practices": {"items": ["Delta: fourth."]},
                "preferences": {"items": ["Pref: a preference."]}
            }}
        })
    }

    const H: &str = "0123456789abcdef";

    fn err_text(r: Result<Vec<Clause>, Vec<String>>) -> String {
        r.unwrap_err().join("\n")
    }

    #[test]
    fn text_hash_vectors() {
        assert_eq!(text_hash(""), "cbf29ce484222325");
        assert_eq!(text_hash("a"), "af63dc4c8601ec8c");
        assert_eq!(text_hash("foobar"), "85944171f73967e8");
        assert_eq!(text_hash("  a \n\t b  "), "e63f991904833892");
        assert_eq!(text_hash("a b"), "e63f991904833892");
        for t in ["", "x", "long text here"] {
            let h = text_hash(t);
            assert_eq!(h.len(), 16);
            assert!(h.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
        }
    }

    #[test]
    fn load_atoms_reads_fixture() {
        let mut b = atom("b");
        b["param"] = json!("config.master_arch");
        let mut cfg = brain(json!([atom("a"), b, atom("c")]), json!({}));
        cfg["primary"]["agents-md"]["atom_groups"] = json!([["a", "c"]]);
        let at = load_atoms(&cfg).unwrap();
        assert_eq!(at.names.into_iter().collect::<Vec<_>>(), ["a", "b", "c"]);
        assert_eq!(
            at.params,
            [("b".to_string(), "config.master_arch".to_string())]
        );
        assert_eq!(at.groups, [vec!["a".to_string(), "c".to_string()]]);
    }

    #[test]
    fn load_atoms_absent_is_default() {
        let cfg = json!({"primary": {"agents-md": {}}});
        assert_eq!(load_atoms(&cfg), Ok(Atoms::default()));
    }

    #[test]
    fn load_atoms_rejects_bad_declarations() {
        let bad = |atoms: Value, groups: Option<Value>| {
            let mut cfg = brain(atoms, json!({}));
            if let Some(g) = groups {
                cfg["primary"]["agents-md"]["atom_groups"] = g;
            }
            load_atoms(&cfg).unwrap_err().join("\n")
        };
        let e = bad(json!([atom("dup"), atom("dup")]), None);
        assert!(
            e.contains("dup") && e.contains("primary.agents-md.atoms"),
            "{e}"
        );
        for n in ["Master", "true"] {
            let e = bad(json!([atom(n)]), None);
            assert!(e.contains(n), "{e}");
        }
        let mut blank = atom("blanky");
        blank["descr_-"] = json!("  ");
        assert!(bad(json!([blank]), None).contains("blanky"));
        let e = bad(json!([atom("a")]), Some(json!([["a", "ghost"]])));
        assert!(e.contains("ghost") && e.contains("atom_groups"), "{e}");
        let e = bad(json!([atom("a")]), Some(json!([["a"]])));
        assert!(e.contains("atom_groups"), "{e}");
        let mut p = atom("pa");
        p["param"] = json!("config.nope");
        let e = bad(json!([p]), None);
        assert!(e.contains("`pa`") && e.contains("does not resolve"), "{e}");
        let mut p = atom("pb");
        p["param"] = json!("config.name");
        let e = bad(json!([p]), None);
        assert!(e.contains("`pb`") && e.contains("is not a boolean"), "{e}");
        let mut p1 = atom("p1");
        p1["param"] = json!("config.master_arch");
        let mut p2 = atom("p2");
        p2["param"] = json!("config.master_arch");
        assert!(bad(json!([p1, p2]), None).contains("config.master_arch"));
    }

    fn entry(formula: &str) -> Value {
        json!({"formula": formula, "text_hash": H})
    }

    #[test]
    fn load_clauses_reads_fixture() {
        let mut cfg = brain(
            json!([atom("a"), atom("b")]),
            json!({"Beta": entry("a -> b"), "Alpha": entry("a")}),
        );
        cfg["primary"]["agents-md"]["static_premises"]["formal"] = json!({"Alpha": entry("!b")});
        let cl = load_clauses(&cfg).unwrap();
        let got: Vec<(&str, &str)> = cl.iter().map(|c| (c.category, c.rule.as_str())).collect();
        assert_eq!(
            got,
            [
                ("static_rules", "Alpha"),
                ("static_rules", "Beta"),
                ("static_premises", "Alpha")
            ]
        );
        assert_eq!(cl[1].formula, parse("a -> b").unwrap());
        assert_eq!(cl[1].text_hash, H);
    }

    #[test]
    fn load_clauses_rejects_undeclared_atom() {
        let cfg = brain(json!([atom("a")]), json!({"Alpha": entry("a & zed")}));
        let e = err_text(load_clauses(&cfg));
        assert!(
            e.contains("atom `zed` is not declared in primary.agents-md.atoms"),
            "{e}"
        );
        assert!(e.contains("Alpha"), "{e}");
    }

    #[test]
    fn load_clauses_rejects_unknown_rule_name() {
        let cfg = brain(json!([atom("a")]), json!({"Pref": entry("a")}));
        let e = err_text(load_clauses(&cfg));
        assert!(e.contains("`Pref` is not a rule of static_rules"), "{e}");
        assert!(e.contains("preferences"), "{e}");
    }

    #[test]
    fn load_clauses_rejects_unparsable_formula() {
        for f in ["a ->", "(a"] {
            let cfg = brain(json!([atom("a")]), json!({"Alpha": entry(f)}));
            let e = err_text(load_clauses(&cfg));
            assert!(e.contains("Alpha") && e.contains("formula"), "{f}: {e}");
        }
    }

    #[test]
    fn load_clauses_rejects_bad_text_hash() {
        let hashes = [None, Some("0123456789ABCDEF"), Some("0123456789abcde")];
        for h in hashes {
            let mut v = entry("a");
            match h {
                Some(h) => v["text_hash"] = json!(h),
                None => {
                    v.as_object_mut().unwrap().remove("text_hash");
                }
            }
            let cfg = brain(json!([atom("a")]), json!({"Alpha": v}));
            let e = err_text(load_clauses(&cfg));
            assert!(e.contains("Alpha") && e.contains("text_hash"), "{h:?}: {e}");
        }
    }

    #[test]
    fn load_clauses_collects_every_error() {
        let cfg = brain(
            json!([atom("a"), atom("a")]),
            json!({"Alpha": entry("a & zed"), "Beta": entry("a ->"), "Nope": entry("a")}),
        );
        let errs = load_clauses(&cfg).unwrap_err();
        let e = errs.join("\n");
        assert!(errs.len() >= 3, "{e}");
        for k in ["`a`", "Beta", "Nope"] {
            assert!(e.contains(k), "{k}: {e}");
        }
    }

    #[test]
    fn load_clauses_checks_atoms_even_when_a_declaration_is_bad() {
        let cfg = brain(
            json!([atom("a"), atom("Bad")]),
            json!({"Alpha": entry("a & zed")}),
        );
        let e = load_clauses(&cfg).unwrap_err().join("\n");
        assert!(e.contains("name `Bad` must be lowercase"), "{e}");
        assert!(e.contains("atom `zed` is not declared"), "{e}");
        assert!(!e.contains("atom `a` is not declared"), "{e}");
    }

    #[test]
    fn no_formal_is_empty() {
        let cfg = json!({"primary": {"agents-md": {
            "static_rules": {"items": ["Alpha: x."]}
        }}});
        assert_eq!(load_clauses(&cfg), Ok(Vec::new()));
    }

    #[test]
    fn same_name_in_two_categories_is_two_clauses() {
        let mut cfg = brain(json!([atom("a")]), json!({"Alpha": entry("a")}));
        cfg["primary"]["agents-md"]["static_premises"]["formal"] = json!({"Alpha": entry("!a")});
        let cl = load_clauses(&cfg).unwrap();
        assert_eq!(cl.len(), 2);
        assert_ne!(cl[0].formula, cl[1].formula);
    }

    // ---------- checks over the clauses ----------

    /// A brain with the given atoms (`master_arch` and `cycle_behavior` carry their param) and
    /// the `(category, [(rule, formula)])` clauses, each with a placeholder hash.
    fn world(atom_names: &[&str], formals: &[(&str, &[(&str, &str)])]) -> Value {
        let list: Vec<Value> = atom_names
            .iter()
            .map(|n| {
                let mut a = atom(n);
                if matches!(*n, "master_arch" | "cycle_behavior") {
                    a["param"] = json!(format!("config.{n}"));
                }
                a
            })
            .collect();
        let mut cfg = brain(json!(list), json!({}));
        cfg["config"]["cycle_behavior"] = json!(false);
        for (cat, rules) in formals {
            let map: serde_json::Map<String, Value> = rules
                .iter()
                .map(|(r, f)| ((*r).to_string(), entry(f)))
                .collect();
            cfg["primary"]["agents-md"][*cat]["formal"] = Value::Object(map);
        }
        cfg
    }

    fn category_errors(cfg: &Value) -> Vec<String> {
        crate::fantastic::CATEGORIES
            .iter()
            .flat_map(|k| category_consistent(cfg, k))
            .collect()
    }

    fn loaded(cfg: &Value) -> (Atoms, Vec<Clause>) {
        (read_atoms(cfg).0, read_clauses(cfg).0)
    }

    #[test]
    fn contradiction_names_both_rules() {
        let cfg = world(
            &["x"],
            &[("static_rules", &[("Alpha", "x"), ("Beta", "!x")])],
        );
        let m = category_consistent(&cfg, "static_rules");
        assert_eq!(m.len(), 1, "{m:?}");
        assert!(m[0].contains("contradiction between"), "{m:?}");
        assert!(m[0].contains("`Alpha`") && m[0].contains("`Beta`"), "{m:?}");
    }

    #[test]
    fn contradiction_across_categories() {
        let cfg = world(
            &["x"],
            &[
                ("static_rules", &[("Alpha", "x")]),
                ("preferences", &[("Pref", "!x")]),
            ],
        );
        assert!(category_errors(&cfg).is_empty());
        let u = union_consistent(&cfg);
        assert_eq!(u.len(), 1, "{u:?}");
        assert!(u[0].contains("`static_rules/Alpha`"), "{u:?}");
        assert!(u[0].contains("`preferences/Pref`"), "{u:?}");
    }

    #[test]
    fn tautology_is_flagged() {
        let cfg = world(
            &["a"],
            &[("static_rules", &[("Alpha", "a | !a"), ("Beta", "true")])],
        );
        let m = non_vacuous(&cfg, "static_rules");
        assert_eq!(m.len(), 2, "{m:?}");
        assert!(m.iter().all(|x| x.contains("is a tautology")), "{m:?}");
        assert!(m[0].contains("`Alpha`") && m[1].contains("`Beta`"), "{m:?}");
    }

    #[test]
    fn unsat_clause_is_flagged() {
        let cfg = world(
            &["a"],
            &[("static_rules", &[("Alpha", "a & !a"), ("Beta", "false")])],
        );
        let m = non_vacuous(&cfg, "static_rules");
        assert_eq!(m.len(), 2, "{m:?}");
        assert!(
            m.iter().all(|x| x.contains("unsatisfiable by itself")),
            "{m:?}"
        );
    }

    #[test]
    fn param_combo_excluded_by_clause() {
        let cfg = world(
            &["cycle_behavior", "master_arch", "y"],
            &[(
                "static_rules",
                &[("Alpha", "(cycle_behavior -> master_arch) & y")],
            )],
        );
        let (at, cl) = loaded(&cfg);
        let want: Vec<Assignment> = [(false, false), (false, true), (true, true)]
            .iter()
            .map(|(c, m)| asg(&[("cycle_behavior", *c), ("master_arch", *m)]))
            .collect();
        assert_eq!(configs(&at, &cl), want);
        assert!(union_consistent(&cfg).is_empty());
        assert!(category_errors(&cfg).is_empty());
    }

    #[test]
    fn contradiction_under_one_param_value_is_not_excluded() {
        let cfg = world(
            &["master_arch", "x"],
            &[(
                "static_rules",
                &[("Alpha", "master_arch -> x"), ("Beta", "!x")],
            )],
        );
        let (at, cl) = loaded(&cfg);
        assert_eq!(configs(&at, &cl).len(), 2);
        let m = category_consistent(&cfg, "static_rules");
        assert_eq!(m.len(), 1, "{m:?}");
        assert!(m[0].contains("`Alpha`") && m[0].contains("`Beta`"), "{m:?}");
        assert!(m[0].contains("master_arch=true"), "{m:?}");
        assert!(!m[0].contains("master_arch=false"), "{m:?}");
    }

    #[test]
    fn empty_config_space_is_an_error() {
        let cfg = world(
            &["master_arch"],
            &[(
                "static_rules",
                &[("Alpha", "master_arch"), ("Beta", "!master_arch")],
            )],
        );
        let u = union_consistent(&cfg);
        assert_eq!(u.len(), 1, "{u:?}");
        assert!(u[0].contains("no config"), "{u:?}");
        assert!(u[0].contains("static_rules/Alpha"), "{u:?}");
        assert!(u[0].contains("static_rules/Beta"), "{u:?}");
        let c = category_consistent(&cfg, "static_rules");
        assert_eq!(c.len(), 1, "{c:?}");
        assert!(c[0].contains("not checked"), "{c:?}");
    }

    #[test]
    fn no_clauses_is_ok() {
        let cfg = world(&[], &[]);
        for k in crate::fantastic::CATEGORIES {
            assert!(wellformed(&cfg, k).is_empty());
            assert!(non_vacuous(&cfg, k).is_empty());
            assert!(category_consistent(&cfg, k).is_empty());
        }
        assert!(atom_errors(&cfg).is_empty());
        assert!(union_consistent(&cfg).is_empty());
        assert_eq!(coverage(&cfg), (0, 0, 6));
        let w = warnings(&cfg);
        assert!(!w.iter().any(|x| x.contains("formal coverage")), "{w:?}");
        assert_eq!(uncovered(&cfg, "static_rules").len(), 2);
        assert!(
            w.iter()
                .all(|x| !x.contains("union-consistent adds nothing")),
            "{w:?}"
        );
    }

    #[test]
    fn too_many_config_atoms_is_not_checked() {
        let n = MAX_CONFIG_ATOMS + 1;
        let names: Vec<String> = (0..n).map(|i| format!("p{i:02}")).collect();
        let list: Vec<Value> = names
            .iter()
            .map(|a| {
                let mut v = atom(a);
                v["param"] = json!(format!("config.{a}"));
                v
            })
            .collect();
        let mut cfg = brain(json!(list), json!({"Alpha": entry("p00 | p01")}));
        cfg["primary"]["agents-md"]["static_premises"]["formal"] =
            json!({"Alpha": entry("p02 | !p03")});
        for a in &names {
            cfg["config"][a] = json!(true);
        }
        let (at, cl) = loaded(&cfg);
        assert!(configs(&at, &cl).is_empty());
        let c = category_consistent(&cfg, "static_rules");
        assert_eq!(c.len(), 1, "{c:?}");
        assert!(c[0].contains("not checked"), "{c:?}");
        let u = union_consistent(&cfg);
        assert_eq!(u.len(), 1, "{u:?}");
        assert!(u[0].contains("not checked"), "{u:?}");
    }

    #[test]
    fn params_outside_configs_warns() {
        let mut cfg = world(
            &["cycle_behavior", "master_arch"],
            &[(
                "static_rules",
                &[("Alpha", "cycle_behavior -> master_arch")],
            )],
        );
        cfg["config"]["cycle_behavior"] = json!(true);
        cfg["config"]["master_arch"] = json!(false);
        let w = warnings(&cfg);
        let out: Vec<&String> = w
            .iter()
            .filter(|x| x.contains("outside the configs"))
            .collect();
        assert_eq!(out.len(), 1, "{w:?}");
        assert!(
            out[0].contains("cycle_behavior=true") && out[0].contains("master_arch=false"),
            "{w:?}"
        );
    }

    #[test]
    fn orphan_message_text() {
        let mut cfg = brain(json!([atom("a")]), json!({}));
        cfg["primary"]["agents-md"]["static_premises"]["formal"] = json!({"Beta": entry("a")});
        let e = load_clauses(&cfg).unwrap_err().join("\n");
        assert!(e.contains("orphan clause"), "{e}");
        assert!(e.contains("it is a rule of static_rules"), "{e}");
    }

    #[test]
    fn forced_param_atom_warns() {
        let cfg = world(
            &["master_arch", "x"],
            &[("static_rules", &[("Alpha", "master_arch"), ("Beta", "!x")])],
        );
        let w = warnings(&cfg);
        let forced: Vec<&String> = w.iter().filter(|x| x.contains("forced to")).collect();
        assert_eq!(forced.len(), 1, "{w:?}");
        assert!(forced[0].contains("master_arch") && forced[0].contains("forced to true"));
        assert!(w.iter().all(|x| !x.contains("`x`")), "{w:?}");
    }

    #[test]
    fn union_trivial_is_said() {
        let said = |cfg: &Value| {
            warnings(cfg)
                .iter()
                .any(|x| x.contains("union-consistent adds nothing"))
        };
        let apart = world(
            &["a", "b"],
            &[
                ("static_rules", &[("Alpha", "a")]),
                ("preferences", &[("Pref", "b")]),
            ],
        );
        assert!(said(&apart));
        let shared = world(
            &["a", "b"],
            &[
                ("static_rules", &[("Alpha", "a")]),
                ("preferences", &[("Pref", "a | b")]),
            ],
        );
        assert!(!said(&shared));
    }

    #[test]
    fn a_stale_clause_is_found() {
        let mut cfg = world(
            &["a"],
            &[("static_rules", &[("Alpha", "a"), ("Beta", "a")])],
        );
        cfg["primary"]["agents-md"]["static_rules"]["formal"]["Alpha"]["text_hash"] =
            json!(text_hash("Alpha: first rule. More."));
        let w = stale(&cfg, "static_rules");
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("`Beta`"), "{w:?}");
        assert!(!warnings(&cfg).iter().any(|x| x.contains("[clause-stale]")));
    }

    #[test]
    fn every_load_error_is_reported_once() {
        let mut cfg = world(
            &["a", "a", "Bad"],
            &[(
                "static_rules",
                &[("Alpha", "a & zed"), ("Beta", "a ->"), ("Nope", "a")],
            )],
        );
        cfg["primary"]["agents-md"]["preferences"]["formal"] = json!({"Alpha": entry("a")});
        let mut got: Vec<String> = crate::fantastic::CATEGORIES
            .iter()
            .flat_map(|k| wellformed(&cfg, k))
            .chain(atom_errors(&cfg))
            .collect();
        let mut want = read_clauses(&cfg).1;
        assert!(want.len() >= 5, "{want:?}");
        got.sort();
        want.sort();
        assert_eq!(got, want);
    }

    #[test]
    fn unused_atom_warns() {
        let cfg = world(&["a", "b"], &[("static_rules", &[("Alpha", "a")])]);
        let w = warnings(&cfg);
        assert!(
            w.iter()
                .any(|x| x
                    == "atom `b` is declared in primary.agents-md.atoms but no clause uses it"),
            "{w:?}"
        );
        assert!(w.iter().all(|x| !x.contains("atom `a`")), "{w:?}");
    }

    #[test]
    fn reports_are_deterministic() {
        let cfg = world(
            &["cycle_behavior", "master_arch", "x", "y"],
            &[
                (
                    "static_rules",
                    &[("Alpha", "master_arch -> x"), ("Beta", "!x | y")],
                ),
                ("preferences", &[("Pref", "master_arch & !y")]),
            ],
        );
        let run = |c: &Value| {
            let mut out = warnings(c);
            out.extend(union_consistent(c));
            out.extend(category_errors(c));
            out.extend(
                crate::fantastic::CATEGORIES
                    .iter()
                    .flat_map(|k| non_vacuous(c, k)),
            );
            out
        };
        let first = run(&cfg);
        assert!(!first.is_empty());
        assert_eq!(first, run(&cfg));
    }

    // ---------- the Lean certificate ----------

    #[test]
    fn lean_is_deterministic_and_every_clause_has_its_witnesses() {
        let cfg = world(
            &["x", "y", "stop"],
            &[
                (
                    "static_rules",
                    &[("Alpha", "x -> y"), ("Beta", "!stop | x")],
                ),
                ("dynamic_premises", &[("Gamma", "x <-> (y & true)")]),
            ],
        );
        let text = lean(&cfg);
        assert_eq!(text, lean(&cfg));
        assert!(text.starts_with("-- generated by pla-build from memory.json; do not edit\n"));
        assert!(text.contains("  «stop» : Bool\n"), "{text}");
        for (cat, rule) in [
            ("static_rules", "Alpha"),
            ("static_rules", "Beta"),
            ("dynamic_premises", "Gamma"),
        ] {
            for tag in ["sat", "falsified"] {
                assert!(
                    text.contains(&format!("theorem «{cat}/{rule}/{tag}»")),
                    "{cat}/{rule}/{tag}: {text}"
                );
            }
            assert!(
                text.contains(&format!("def «{rule}» (w : World)")),
                "{text}"
            );
        }
        assert!(
            text.contains("theorem «all/every allowed config»"),
            "{text}"
        );
        assert!(
            text.contains("theorem «static_rules/every allowed config» : (fun (w : World) =>"),
            "{text}"
        );
        assert!(text.contains("def «wit/all» : World := {"), "{text}");
        assert!(!text.contains("params now"), "{text}");
        assert!(text.ends_with("end Plalast\n"));
    }

    #[test]
    fn lean_says_a_contradiction_is_not_certified_and_writes_no_theorem_for_it() {
        let cfg = world(
            &["x"],
            &[("static_rules", &[("Alpha", "x"), ("Beta", "!x")])],
        );
        let text = lean(&cfg);
        assert!(
            text.contains("theorem «static_rules/contradiction Alpha & Beta (config no params)» : ∀ «x» : Bool,"),
            "{text}"
        );
        assert!(!text.contains("nothing certified"), "{text}");
        assert!(
            !text.contains("theorem «static_rules/every allowed config»"),
            "{text}"
        );
        assert!(!text.contains("«wit/static_rules»"), "{text}");
        assert!(text.contains("theorem «static_rules/Alpha/sat»"), "{text}");
    }

    /// Atoms of a toy brain with a boolean param each (`config.<name>`), set to `value`.
    fn with_params(cfg: &mut Value, names: &[&str], value: bool) {
        let list: Vec<Value> = names
            .iter()
            .map(|n| {
                let mut a = atom(n);
                a["param"] = json!(format!("config.{n}"));
                cfg["config"][*n] = json!(value);
                a
            })
            .collect();
        cfg["primary"]["agents-md"]["atoms"] = json!(list);
    }

    #[test]
    fn lean_quantifies_over_every_allowed_config_with_groups() {
        let mut cfg = world(
            &["x"],
            &[("static_rules", &[("Alpha", "(g1 -> x) & (p -> q)")])],
        );
        with_params(&mut cfg, &["x", "g1", "g2", "p", "q"], false);
        cfg["primary"]["agents-md"]["atom_groups"] = json!([["g1", "g2"]]);
        cfg["config"]["g2"] = json!(true);
        cfg["config"]["x"] = json!(false);
        let text = lean(&cfg);
        let a = read_atoms(&cfg).0;
        let cl = read_clauses(&cfg).0;
        let n = configs(&a, &cl).len();
        assert!(n > 0 && n < 32, "{n}");
        // The exactly-one term of the group is in `allowed`.
        assert!(text.contains("(«g1».toNat + «g2».toNat == 1)"), "{text}");
        let arms = text
            .lines()
            .skip_while(|l| !l.starts_with("def «wit/static_rules»"))
            .skip(2)
            .take_while(|l| l.starts_with("  | "))
            .count();
        assert_eq!(arms, n + 1, "{text}");
        assert!(text.contains("  | _, _, _, _, _ => {"), "{text}");
        assert!(
            text.contains("theorem «params now are allowed» : allowed false true false false false = true := by decide"),
            "{text}"
        );
        // Params outside the allowed configs: a comment, no theorem.
        cfg["config"]["g1"] = json!(true);
        let text = lean(&cfg);
        assert!(text.contains("-- params now ("), "{text}");
        assert!(!text.contains("theorem «params now"), "{text}");
    }

    #[test]
    fn lean_certifies_per_config_above_eight_config_atoms() {
        let names: Vec<String> = (1..=9).map(|i| format!("p{i}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut cfg = world(&["x"], &[("static_rules", &[("Alpha", "p1 -> p2")])]);
        with_params(&mut cfg, &refs, false);
        let text = lean(&cfg);
        assert!(
            text.contains("-- more than 8 config atoms: certified per config, not for all"),
            "{text}"
        );
        assert!(!text.contains("every allowed config"), "{text}");
        assert!(
            text.contains("theorem «static_rules/config p1=false,"),
            "{text}"
        );
    }

    #[test]
    fn lean_marks_vacuous_clauses_instead_of_proving_them() {
        let cfg = world(&["x"], &[("static_rules", &[("Alpha", "x | !x")])]);
        let text = lean(&cfg);
        assert!(text.contains("theorem «static_rules/Alpha/sat»"), "{text}");
        assert!(
            text.contains("theorem «static_rules/Alpha/never false» : ∀ «x» : Bool, (!((«x» || !(«x»)))) = false := by decide"),
            "{text}"
        );
    }

    #[test]
    fn a_guillemet_in_a_rule_name_is_an_error() {
        let mut cfg = world(&["x"], &[("static_rules", &[("Al«pha", "x")])]);
        cfg["primary"]["agents-md"]["static_rules"]["items"] = json!(["Al«pha: first."]);
        let e = load_clauses(&cfg).unwrap_err().join("\n");
        assert!(e.contains("cannot be written in the generated Lean"), "{e}");
        assert!(!lean(&cfg).contains("Al«pha"));
    }

    #[test]
    fn vacuity_and_staleness_agree_with_the_checks_built_on_them() {
        let mut cfg = world(
            &["x"],
            &[("static_rules", &[("Alpha", "x | !x"), ("Beta", "x & !x")])],
        );
        let (atoms, clauses) = loaded(&cfg);
        let by_clause: Vec<String> = clauses.iter().flat_map(|c| vacuity(&atoms, c)).collect();
        assert_eq!(by_clause, non_vacuous(&cfg, "static_rules"));
        assert_eq!(by_clause.len(), 2, "{by_clause:?}");
        assert!(
            clauses.iter().all(|c| is_stale(&cfg, c)),
            "placeholder hash"
        );
        cfg["primary"]["agents-md"]["static_rules"]["formal"]["Alpha"]["text_hash"] =
            json!(text_hash("Alpha: first rule. More."));
        let (_, clauses) = loaded(&cfg);
        let alpha = clauses.iter().find(|c| c.rule == "Alpha").unwrap();
        assert!(!is_stale(&cfg, alpha));
    }

    fn marked(extra: Value) -> Value {
        let mut cfg = world(
            &["x", "y"],
            &[
                ("static_rules", &[("Alpha", "x")]),
                ("dynamic_premises", &[("Gamma", "y")]),
            ],
        );
        cfg["primary"]["agents-md"]["static_rules"]["formal"]["Beta"] = extra;
        cfg
    }

    fn mark() -> Value {
        json!({"discharged_by": "union", "text_hash": H})
    }

    #[test]
    fn a_union_mark_is_no_clause() {
        let cfg = marked(mark());
        assert_eq!(read_clauses(&cfg).1, Vec::<String>::new());
        let (_, clauses) = loaded(&cfg);
        assert!(clauses.iter().all(|c| c.rule != "Beta"));
        assert_eq!(
            discharged(&cfg),
            vec![Discharged {
                category: "static_rules",
                rule: "Beta".to_string(),
                text_hash: H.to_string()
            }]
        );
        assert!(lean(&cfg)
            .contains("-- Beta (static_rules): discharged by «all/every allowed config» below\n"));
        assert!(!lean(&cfg).contains("«Beta»"));
        assert!(is_stale_mark(&cfg, &discharged(&cfg)[0]));
        let w = stale(&cfg, "static_rules").join("\n");
        assert!(w.contains("`Beta` [clause-stale]"), "{w}");
    }

    #[test]
    fn a_bad_union_mark_is_an_error() {
        let mut both = mark();
        both["formula"] = json!("x");
        let e = read_clauses(&marked(both)).1.join("\n");
        assert!(
            e.contains("either `formula` or `discharged_by`, not both"),
            "{e}"
        );
        let other = json!({"discharged_by": "other", "text_hash": H});
        let cfg = marked(other);
        let e = read_clauses(&cfg).1.join("\n");
        assert!(e.contains("`discharged_by` must be \"union\""), "{e}");
        assert!(discharged(&cfg).is_empty());
        let mut cfg = marked(mark());
        cfg["primary"]["agents-md"]["static_rules"]["formal"]["Nope"] = mark();
        let e = read_clauses(&cfg).1.join("\n");
        assert!(e.contains("orphan clause"), "{e}");
    }

    fn toy(atoms: &[&str], params: &[(&str, &str)], rules: &[(&str, &str, &str)]) -> Value {
        let mut list: Vec<Value> = atoms.iter().map(|n| atom(n)).collect();
        for (n, p) in params {
            let mut a = atom(n);
            a["param"] = json!(p);
            list.push(a);
        }
        let mut cfg = json!({"config": {"master_arch": true}, "primary": {"problems": {}, "agents-md": {"atoms": list}}});
        for (cat, name, f) in rules {
            let text = format!("{name}: t.");
            let md = &mut cfg["primary"]["agents-md"][*cat];
            if md.is_null() {
                *md = json!({"items": [], "formal": {}});
            }
            md["items"].as_array_mut().unwrap().push(json!(text));
            md["formal"][*name] = json!({"formula": f, "text_hash": text_hash(&text)});
        }
        cfg
    }

    #[test]
    fn lean_proves_tautologies_unsatisfiable_clauses_and_conflicts() {
        let cfg = toy(
            &["x", "y", "z"],
            &[("m", "config.master_arch")],
            &[
                ("static_rules", "A", "x & y"),
                ("static_rules", "T", "z | !z"),
                ("static_rules", "U", "z & !z"),
                ("dynamic_premises", "B", "m -> !x & y"),
            ],
        );
        let text = lean(&cfg);
        assert!(
            text.contains("theorem «static_rules/T/never false»"),
            "{text}"
        );
        assert!(
            text.contains("theorem «static_rules/U/never true»"),
            "{text}"
        );
        assert!(
            text.contains("theorem «static_rules/contradiction U (config m=false)»"),
            "{text}"
        );
        assert!(!text.contains("nothing certified"), "{text}");
        assert!(!text.contains("DRAT"), "{text}");
        assert_eq!(certified_contradictions(&text), 6, "{text}");
        // Without the unsatisfiable clause, the conflict between two rules of two categories.
        let cfg = toy(
            &["x", "y"],
            &[("m", "config.master_arch")],
            &[
                ("static_rules", "A", "x & y"),
                ("dynamic_premises", "B", "m -> !x & y"),
            ],
        );
        let text = lean(&cfg);
        assert!(
            text.contains("theorem «all/contradiction static_rules/A & dynamic_premises/B (config m=true)» : ∀ «x» «y» : Bool, ((«x» && «y») && (!(true) || (!(«x») && «y»))) = false := by decide"),
            "{text}"
        );
        assert!(!text.contains("theorem «all/every allowed config»"));
    }

    #[test]
    fn lean_does_not_certify_above_twelve_atoms() {
        let names: Vec<String> = (1..=13).map(|i| format!("a{i}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let f = format!("{} & !a1", names.join(" & "));
        let cfg = toy(&refs, &[], &[("static_rules", "U", f.as_str())]);
        let text = lean(&cfg);
        assert!(
            text.contains("-- static_rules/U/never true: not certified in Lean (more than 12 atoms; needs a DRAT/LRAT certificate)"),
            "{text}"
        );
        assert!(
            !text.contains("theorem «static_rules/U/never true»"),
            "{text}"
        );
    }

    #[test]
    fn lean_adds_the_group_constraint_and_the_empty_space() {
        let mut cfg = toy(&["g1", "g2"], &[], &[("static_rules", "U", "g1 & g2")]);
        cfg["primary"]["agents-md"]["atom_groups"] = json!([["g1", "g2"]]);
        let text = lean(&cfg);
        assert!(
            text.contains("(((«g1»).toNat + («g2»).toNat) == 1)")
                || text.contains("((«g1»).toNat + («g2»).toNat == 1)"),
            "{text}"
        );
        assert!(
            text.contains("theorem «static_rules/U/never true» : ∀ «g1» «g2» : Bool,"),
            "{text}"
        );
        assert!(
            text.contains("theorem «no allowed config» : ∀ «g1» «g2» : Bool, allowed «g1» «g2» = false := by decide"),
            "{text}"
        );
        let cfg = toy(
            &[],
            &[("m", "config.master_arch")],
            &[("static_rules", "U", "m & !m")],
        );
        let text = lean(&cfg);
        assert!(
            text.contains(
                "theorem «no allowed config» : ∀ «m» : Bool, allowed «m» = false := by decide"
            ),
            "{text}"
        );
    }

    #[test]
    fn lean_rereads_every_formula_and_ties_the_notation_to_the_parser() {
        let cfg = world(
            &["x", "y"],
            &[
                (
                    "static_rules",
                    &[("Alpha", "x -> y -> x"), ("Beta", "!x | y")],
                ),
                ("dynamic_premises", &[("Gamma", "x <-> y <-> true")]),
            ],
        );
        let text = lean(&cfg);
        assert!(
            text.contains("def «imp» (a b : Bool) : Bool := !a || b\n"),
            "{text}"
        );
        assert_eq!(parse_checks(&text), 3, "{text}");
        assert!(
            text.contains("theorem «static_rules/Alpha/parsed» : ∀ «x» «y» : Bool, (x  ⇒  y  ⇒  x) = «static_rules».«Alpha» { «x» := «x», «y» := «y» } := by decide"),
            "{text}"
        );
        // The header has the associativity and order the parser has.
        let x = || Box::new(Formula::Atom("a".into()));
        let (b, c) = (
            Box::new(Formula::Atom("b".into())),
            Box::new(Formula::Atom("c".into())),
        );
        assert_eq!(
            parse("a -> b -> c").unwrap(),
            Formula::Implies(x(), Box::new(Formula::Implies(b.clone(), c.clone())))
        );
        assert_eq!(
            parse("a <-> b <-> c").unwrap(),
            Formula::Iff(Box::new(Formula::Iff(x(), b)), c)
        );
        assert!(LEAN_NOTATION.contains("infixr:25 \" ⇒ \" => «imp»"));
        assert!(LEAN_NOTATION.contains("infixl:20 \" ⇔ \" => «iffb»"));
    }

    #[test]
    fn lean_text_replaces_the_connectives_in_order() {
        assert_eq!(lean_text("a <-> b -> c"), "a  ⇔  b  ⇒  c");
        assert_eq!(lean_text("!a & (b | c)"), "!a  &&  (b  ||  c)");
    }

    #[test]
    fn lean_does_not_cross_check_above_twelve_atoms() {
        let names: Vec<String> = (1..=13).map(|i| format!("a{i}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let f = names.join(" & ");
        let cfg = toy(&refs, &[], &[("static_rules", "U", f.as_str())]);
        let text = lean(&cfg);
        assert!(
            text.contains("-- static_rules/U/parsed: not cross-checked (more than 12 atoms)"),
            "{text}"
        );
        assert_eq!(parse_checks(&text), 0);
    }

    #[test]
    fn a_lean_keyword_is_not_an_atom_name() {
        for kw in [
            "end", "fun", "at", "by", "do", "if", "then", "else", "let", "in", "have", "show",
            "from", "open", "match", "with", "where", "and",
        ] {
            let cfg = brain(json!([atom(kw)]), json!({}));
            let e = load_atoms(&cfg).unwrap_err().join("\n");
            assert!(e.contains("is a Lean keyword"), "{kw}: {e}");
        }
        assert!(load_atoms(&brain(json!([atom("endpoint")]), json!({}))).is_ok());
    }
}
