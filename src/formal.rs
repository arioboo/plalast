//! Propositional formulas for the rules of AGENTS.md: a small parser, an evaluator, a SAT-based
//! `solve` (the smallest model under fixed atoms) and `conflict` (a minimal set of rules that
//! cannot hold together), pure and without side effects. Syntax: atoms `[a-z][a-z0-9_]*`, `true`, `false`, `!`, `&`, `|`, `->`,
//! `<->` and parentheses; precedence `!` > `&` > `|` > `->` > `<->`, with `->` right associative.
//!
//! The memory holds them as clauses: `primary.agents-md.atoms` declares the atoms and each
//! category may hold a `formal` map (rule name to `{formula, text_hash}`). [`load_atoms`] and
//! [`load_clauses`] read and check them, collecting every error; [`text_hash`] hashes a rule text.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use splr::{Certificate, Config, SolveIF, Solver, SolverError};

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

/// Parses a formula; any malformed text is an `Err`, never a panic.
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

/// The truth value of `f` under `a`; an atom missing from `a` is an `Err`.
pub fn eval(f: &Formula, a: &Assignment) -> Result<bool, String> {
    Ok(match f {
        Formula::Atom(n) => *a.get(n).ok_or_else(|| format!("atom `{n}` has no value"))?,
        Formula::Const(b) => *b,
        Formula::Not(x) => !eval(x, a)?,
        Formula::And(x, y) => eval(x, a)? && eval(y, a)?,
        Formula::Or(x, y) => eval(x, a)? || eval(y, a)?,
        Formula::Implies(x, y) => !eval(x, a)? || eval(y, a)?,
        Formula::Iff(x, y) => eval(x, a)? == eval(y, a)?,
    })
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

    /// Whether the clauses plus the `fixed` literals (each as a unit clause: splr has no
    /// assumptions, and the sizes are tiny) have a model. A fresh solver per call.
    fn sat(&self, fixed: &[Lit]) -> bool {
        let mut cnf = self.clauses.clone();
        cnf.extend(fixed.iter().map(|l| vec![*l]));
        // Keep `enable_eliminator` on (the default): with it off splr returns a wrong UNSAT.
        let config = Config {
            quiet_mode: true,
            ..Config::default()
        };
        // Loading may already settle the answer: then `try_from` returns it as its `Err`.
        let answer = match Solver::try_from((config, cnf.as_slice())) {
            Ok(mut solver) => solver.solve(),
            Err(settled) => settled,
        };
        match answer {
            Ok(Certificate::SAT(_)) => true,
            Ok(Certificate::UNSAT) => false,
            // splr reports a contradiction found at the root as an error.
            Err(SolverError::EmptyClause | SolverError::RootLevelConflict(_)) => false,
            // Any other error is a bug: panic, because `false` would report a false contradiction.
            Err(e) => panic!("splr failed: {e:?}"),
        }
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
                    Some(c) => {
                        format!("{at}: `{rule}` is not a rule of {key}, it is a rule of {c}")
                    }
                    None => format!("{at}: `{rule}` is not a rule of {key}"),
                });
                continue;
            }
            if let Some(c) = read_clause(key, rule, v, &at, &atoms, &mut errs) {
                found.push(c);
            }
        }
        found.sort_by_key(|c| names.iter().position(|n| *n == c.rule));
        out.extend(found);
    }
    if errs.is_empty() {
        Ok(out)
    } else {
        Err(errs)
    }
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
        text_hash: hash.to_string(),
    })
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
}
