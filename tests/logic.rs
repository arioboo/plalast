//! Logic tests: the contracts (`ensures`) of the Verus-verified functions in `src/verified.rs`,
//! checked at run time over whole small domains and the edges. Verus proves them for every input;
//! these keep them checked on machines without Verus. Precarious: they sample, they do not prove.

use plalast::calc::{eval, Rational};
use plalast::fantastic::rule_name;
use plalast::formal::text_hash;
use plalast::formal::{eval as formula_eval, parse};
use plalast::verified::{eval_v, exists_model, heading_hashes, ladder, ordered_number, VFormula};

#[test]
fn heading_hashes_keeps_its_contract() {
    let edges = [u64::MAX - 1, u64::MAX];
    for level in (0..=1000).chain(edges) {
        let n = heading_hashes(level);
        assert!((1..=6).contains(&n), "level {level} -> {n}");
        if (1..=6).contains(&level) {
            assert_eq!(n, level);
        }
    }
}

/// The pure calculator obeys the laws of arithmetic on a grid of exact values: `a + b - b == a`,
/// commutativity, distributivity, and `a / b * b == a` for every `b` that is not zero.
#[test]
fn calc_obeys_the_laws_of_arithmetic() {
    let values: Vec<Rational> = (-6..=6)
        .flat_map(|n| (1..=4).map(move |d| Rational::new(n, d).unwrap()))
        .collect();
    for &a in &values {
        for &b in &values {
            assert_eq!(a.checked_add(b).unwrap().checked_sub(b).unwrap(), a);
            assert_eq!(a.checked_add(b).unwrap(), b.checked_add(a).unwrap());
            assert_eq!(a.checked_mul(b).unwrap(), b.checked_mul(a).unwrap());
            for &c in values.iter().step_by(7) {
                let left = a.checked_mul(b.checked_add(c).unwrap()).unwrap();
                assert_eq!(
                    left,
                    a.checked_mul(b)
                        .unwrap()
                        .checked_add(a.checked_mul(c).unwrap())
                        .unwrap()
                );
            }
            if b.numerator() != 0 {
                assert_eq!(a.checked_div(b).unwrap().checked_mul(b).unwrap(), a);
            }
        }
    }
    // The text form agrees with the value form.
    assert_eq!(eval("(3/4) * (8/3) - 1").unwrap().to_string(), "1");
}

#[test]
fn ordered_number_keeps_its_contract() {
    // `requires index < u64::MAX`: the inputs stay inside it.
    for index in (0..=1000).chain([u64::MAX - 2, u64::MAX - 1]) {
        let n = ordered_number(index);
        assert_eq!(n, index + 1);
        assert!(n >= 1);
    }
}

/// A rule's name is its text up to the first `:` or `. `, so problems can point at it.
#[test]
fn rule_names_stop_at_the_first_colon_or_full_stop() {
    assert_eq!(
        rule_name("Pareto rule: 20% of the effort..."),
        "Pareto rule"
    );
    assert_eq!(
        rule_name("No duplication. Only one way..."),
        "No duplication"
    );
    assert_eq!(
        rule_name("Zettelkasten markdown spirit."),
        "Zettelkasten markdown spirit"
    );
    assert_eq!(
        rule_name("Enforce, don't ask: rules that..."),
        "Enforce, don't ask"
    );
    assert_eq!(
        rule_name("Verification (precarious, growing): x"),
        "Verification (precarious, growing)"
    );
}

/// Contracts of `plalast::formal`: `solve`, `conflict` and `parse`, over fixed examples.
mod formal_contracts {
    use plalast::formal::{atoms, conflict, eval, parse, solve, Assignment, Formula};

    fn fs(srcs: &[&str]) -> Vec<Formula> {
        srcs.iter().map(|s| parse(s).unwrap()).collect()
    }

    fn fixed(pairs: &[(&str, bool)]) -> Assignment {
        pairs.iter().map(|(n, v)| (n.to_string(), *v)).collect()
    }

    fn rules(srcs: &[&str]) -> Vec<(String, Formula)> {
        srcs.iter()
            .enumerate()
            .map(|(i, s)| (format!("r{i}"), parse(s).unwrap()))
            .collect()
    }

    const SETS: [&[&str]; 4] = [
        &["a -> b", "b -> c", "a"],
        &["a | b", "!a | !b", "a <-> !c"],
        &["true", "x & (y | !z)"],
        &["p <-> q", "q <-> r", "p & !r"],
    ];

    #[test]
    fn solve_returns_models_that_satisfy_every_formula_and_fixed_atom() {
        let fixes = [
            vec![],
            vec![("a", true)],
            vec![("b", false)],
            vec![("z", true), ("c", false)],
        ];
        for set in SETS {
            let formulas = fs(set);
            for fix in &fixes {
                let fixed = fixed(fix);
                if let Some(m) = solve(&formulas, &fixed) {
                    for f in &formulas {
                        assert!(eval(f, &m).unwrap(), "{set:?} {fix:?} -> {m:?}");
                        for a in atoms(f) {
                            assert!(m.contains_key(&a));
                        }
                    }
                    for (n, v) in &fixed {
                        assert_eq!(m.get(n), Some(v), "{set:?} {fix:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn solve_is_none_exactly_when_conflict_is_not_empty() {
        let fixes = [vec![], vec![("a", false)], vec![("b", false), ("c", false)]];
        for set in SETS {
            let rs = rules(set);
            let formulas: Vec<Formula> = rs.iter().map(|(_, f)| f.clone()).collect();
            for fix in &fixes {
                let fixed = fixed(fix);
                assert_eq!(
                    solve(&formulas, &fixed).is_none(),
                    !conflict(&rs, &fixed).is_empty(),
                    "{set:?} {fix:?}"
                );
            }
        }
        // At least one case really is unsatisfiable, so the check above is not vacuous.
        let rs = rules(SETS[3]);
        assert!(!conflict(&rs, &Assignment::new()).is_empty());
        assert!(!conflict(&rules(SETS[0]), &fixed(&[("c", false)])).is_empty());
    }

    #[test]
    fn removing_any_rule_of_a_conflict_leaves_the_rest_satisfiable() {
        let cases = [
            (SETS[3], vec![]),
            (SETS[0], vec![("c", false)]),
            (SETS[1], vec![("a", true), ("b", true)]),
        ];
        for (set, fix) in cases {
            let rs = rules(set);
            let fixed = fixed(&fix);
            let names = conflict(&rs, &fixed);
            assert!(!names.is_empty(), "{set:?} {fix:?}");
            for name in &names {
                let rest: Vec<Formula> = rs
                    .iter()
                    .filter(|(n, _)| n != name)
                    .map(|(_, f)| f.clone())
                    .collect();
                assert!(solve(&rest, &fixed).is_some(), "{set:?} without {name}");
            }
        }
    }

    #[test]
    fn parse_rejects_malformed_input_without_panicking() {
        let bad = [
            "",
            "(",
            ")",
            "a &",
            "& a",
            "a b",
            "a -> ",
            "!",
            "a <-> <-> b",
            "(a | b",
            "a | b)",
            "A",
            "1a",
            "a ? b",
            "a - b",
            "a <- b",
            "!!",
            "()",
            "a &| b",
            "\u{e9}",
        ];
        for src in bad {
            assert!(parse(src).is_err(), "`{src}` should be rejected");
        }
    }
}

/// `text_hash` is FNV-1a 64 over the text with its whitespace normalized: known vectors, 16
/// lowercase hex digits, and the same value however the whitespace is written.
#[test]
fn text_hash_keeps_its_contract() {
    assert_eq!(text_hash(""), "cbf29ce484222325");
    assert_eq!(text_hash("a"), "af63dc4c8601ec8c");
    assert_eq!(text_hash("foobar"), "85944171f73967e8");
    assert_eq!(text_hash("  a \n\t b  "), "e63f991904833892");
    assert_eq!(text_hash("a b"), text_hash(" a\t\tb\n"));
    for t in ["", "a", "Single source: x", "  spaced   out  "] {
        let h = text_hash(t);
        assert_eq!(h.len(), 16);
        assert!(h
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    }
}

/// `ladder` over all 32 inputs: the stars are the number of leading `true`s, and each star
/// holds iff it and every star below it hold.
#[test]
fn ladder_keeps_its_contract() {
    for bits in 0..32u8 {
        let b = |i: u8| (bits >> i) & 1 == 1;
        let (d, f, c, u, l) = (b(0), b(1), b(2), b(3), b(4));
        let r = ladder(d, f, c, u, l);
        assert!(r <= 5);
        assert_eq!(r >= 1, d);
        assert_eq!(r >= 2, d && f);
        assert_eq!(r >= 3, d && f && c);
        assert_eq!(r >= 4, d && f && c && u);
        assert_eq!(r >= 5, d && f && c && u && l);
    }
}

fn atom(i: usize) -> Box<VFormula> {
    Box::new(VFormula::Atom(i))
}

/// `eval_v` keeps its contract: the truth tables of every connective, and `None` for an atom
/// outside the values.
#[test]
fn eval_v_keeps_its_contract() {
    type Make = fn(Box<VFormula>, Box<VFormula>) -> VFormula;
    let table: [(Make, [bool; 4]); 4] = [
        (VFormula::And, [false, false, false, true]),
        (VFormula::Or, [false, true, true, true]),
        (VFormula::Implies, [true, true, false, true]),
        (VFormula::Iff, [true, false, false, true]),
    ];
    for (make, want) in table {
        for (row, w) in want.iter().enumerate() {
            let (p, q) = (row & 2 != 0, row & 1 != 0);
            let f = make(atom(0), atom(1));
            assert_eq!(eval_v(&f, &vec![p, q]), Some(*w), "row {row}");
            assert_eq!(eval_v(&f, &vec![p]), None);
        }
    }
    for p in [false, true] {
        assert_eq!(eval_v(&VFormula::Not(atom(0)), &vec![p]), Some(!p));
        assert_eq!(eval_v(&VFormula::Const(p), &vec![]), Some(p));
    }
    assert_eq!(eval_v(&VFormula::Atom(0), &vec![]), None);
}

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    fn formula(&mut self, depth: u32) -> VFormula {
        if depth == 0 || self.next(4) == 0 {
            return if self.next(8) == 0 {
                VFormula::Const(self.next(2) == 1)
            } else {
                VFormula::Atom(self.next(4) as usize)
            };
        }
        let x = Box::new(self.formula(depth - 1));
        if self.next(5) == 0 {
            return VFormula::Not(x);
        }
        let y = Box::new(self.formula(depth - 1));
        match self.next(4) {
            0 => VFormula::And(x, y),
            1 => VFormula::Or(x, y),
            2 => VFormula::Implies(x, y),
            _ => VFormula::Iff(x, y),
        }
    }
}

/// `exists_model` agrees with brute force over 4 atoms on seeded random formulas, for prefixes of
/// length 0 to 2, and leaves the prefix as it was.
#[test]
fn exists_model_matches_brute_force() {
    let mut rng = Rng(7);
    for _ in 0..200 {
        let fs: Vec<VFormula> = (0..1 + rng.next(3)).map(|_| rng.formula(3)).collect();
        let len = rng.next(3) as usize;
        let prefix: Vec<bool> = (0..len).map(|_| rng.next(2) == 1).collect();
        let brute = (0..16u32).any(|bits| {
            let a: Vec<bool> = (0..4).map(|i| (bits >> i) & 1 == 1).collect();
            a[..len] == prefix[..] && fs.iter().all(|f| eval_v(f, &a) == Some(true))
        });
        let mut a = prefix.clone();
        assert_eq!(exists_model(&fs, &mut a, 4), brute, "{prefix:?}");
        assert_eq!(a, prefix);
    }
}

/// `formal::eval`, which runs `eval_v`, agrees with the truth tables on parsed formulas, and keeps
/// its error for a missing atom.
#[test]
fn formal_eval_runs_the_verified_evaluator() {
    let f = parse("a & (b -> !c) <-> d").unwrap();
    for bits in 0..16u32 {
        let v = |i: u32| (bits >> i) & 1 == 1;
        let a = [("a", v(0)), ("b", v(1)), ("c", v(2)), ("d", v(3))]
            .into_iter()
            .map(|(n, b)| (n.to_string(), b))
            .collect();
        let want = (v(0) && (!v(1) || !v(2))) == v(3);
        assert_eq!(formula_eval(&f, &a), Ok(want));
    }
    let a = [("a".to_string(), true)].into_iter().collect();
    assert_eq!(
        formula_eval(&parse("a & b").unwrap(), &a),
        Err("atom `b` has no value".to_string())
    );
}
