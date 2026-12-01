//! Propositional formulas for the rules of AGENTS.md: a small parser, an evaluator, a SAT-based
//! `solve` (the smallest model under fixed atoms) and `conflict` (a minimal set of rules that
//! cannot hold together), pure and without side effects. Syntax: atoms `[a-z][a-z0-9_]*`, `true`, `false`, `!`, `&`, `|`, `->`,
//! `<->` and parentheses; precedence `!` > `&` > `|` > `->` > `<->`, with `->` right associative.

use std::collections::{BTreeMap, BTreeSet};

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
    let mut decided: Vec<Lit> = Vec::new();
    for n in &names {
        let l = enc.vars[n];
        let want = match fixed.get(n) {
            Some(true) => l,
            Some(false) => -l,
            None => -l,
        };
        decided.push(want);
        if !enc.sat(&decided) {
            if fixed.contains_key(n) {
                return None;
            }
            *decided.last_mut()? = l;
        }
    }
    if !enc.sat(&decided) {
        return None;
    }
    Some(
        names
            .iter()
            .zip(&decided)
            .map(|(n, l)| (n.clone(), *l > 0))
            .collect(),
    )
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
}
