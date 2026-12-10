//! Formally verified helpers. `cargo verus verify` proves their `ensures`;
//! a normal `cargo build` compiles them as plain Rust (specs are erased).

use vstd::prelude::*;

verus! {

/// Number of `#` for a markdown heading of `level`: always 1..=6, and equal to
/// `level` whenever `level` is already valid.
// Explicit comparisons, not `u64::clamp`: Verus proves the `ensures` from these branches.
#[allow(clippy::manual_clamp)]
#[must_use]
pub fn heading_hashes(level: u64) -> (n: u64)
    ensures
        1 <= n <= 6,
        1 <= level <= 6 ==> n == level,
{
    if level < 1 {
        1
    } else if level > 6 {
        6
    } else {
        level
    }
}

/// Number shown for the item at `index` of an ordered list: the 0-based index plus one.
/// `requires` keeps the addition from overflowing; `ensures` states the whole contract.
#[must_use]
pub fn ordered_number(index: u64) -> (n: u64)
    requires
        index < u64::MAX,
    ensures
        n == index + 1,
        n >= 1,
{
    index + 1
}

/// The stars of a rule on the ladder of `agents/guides/guia_verificacion.md`: the number of
/// leading `true`s of declared, formalized, consistent in its category, consistent with all
/// (union) and certified by Lean. A star is never given over a missing one.
#[must_use]
pub fn ladder(d: bool, f: bool, c: bool, u: bool, l: bool) -> (r: u8)
    ensures
        r <= 5,
        (r >= 1) == d,
        (r >= 2) == (d && f),
        (r >= 3) == (d && f && c),
        (r >= 4) == (d && f && c && u),
        (r >= 5) == (d && f && c && u && l),
{
    if !d {
        0
    } else if !f {
        1
    } else if !c {
        2
    } else if !u {
        3
    } else if !l {
        4
    } else {
        5
    }
}

/// A propositional formula over atoms numbered from 0: the verified twin of `formal::Formula`.
pub enum VFormula {
    Atom(usize),
    Const(bool),
    Not(Box<VFormula>),
    And(Box<VFormula>, Box<VFormula>),
    Or(Box<VFormula>, Box<VFormula>),
    Implies(Box<VFormula>, Box<VFormula>),
    Iff(Box<VFormula>, Box<VFormula>),
}

/// Every atom index is below n.
pub open spec fn wf(f: VFormula, n: nat) -> bool
    decreases f,
{
    match f {
        VFormula::Atom(i) => i < n,
        VFormula::Const(_) => true,
        VFormula::Not(x) => wf(*x, n),
        VFormula::And(x, y) | VFormula::Or(x, y) | VFormula::Implies(x, y) | VFormula::Iff(x, y) => wf(*x, n) && wf(*y, n),
    }
}

/// The meaning of a formula: the classical truth tables.
pub open spec fn sem(f: VFormula, a: Seq<bool>) -> bool
    decreases f,
{
    match f {
        VFormula::Atom(i) => a[i as int],
        VFormula::Const(b) => b,
        VFormula::Not(x) => !sem(*x, a),
        VFormula::And(x, y) => sem(*x, a) && sem(*y, a),
        VFormula::Or(x, y) => sem(*x, a) || sem(*y, a),
        VFormula::Implies(x, y) => !sem(*x, a) || sem(*y, a),
        VFormula::Iff(x, y) => sem(*x, a) == sem(*y, a),
    }
}

/// The evaluator: None when an atom has no value, else the meaning.
// Explicit matches, as in the rest of this file: Verus proves the `ensures` from these branches.
#[allow(clippy::manual_map)]
pub fn eval_v(f: &VFormula, a: &Vec<bool>) -> (r: Option<bool>)
    ensures
        r.is_some() == wf(*f, a@.len()),
        r.is_some() ==> r.unwrap() == sem(*f, a@),
    decreases f,
{
    match f {
        VFormula::Atom(i) => if *i < a.len() { Some(a[*i]) } else { None },
        VFormula::Const(b) => Some(*b),
        VFormula::Not(x) => match eval_v(x, a) { Some(v) => Some(!v), None => None },
        VFormula::And(x, y) => match (eval_v(x, a), eval_v(y, a)) { (Some(p), Some(q)) => Some(p && q), _ => None },
        VFormula::Or(x, y) => match (eval_v(x, a), eval_v(y, a)) { (Some(p), Some(q)) => Some(p || q), _ => None },
        VFormula::Implies(x, y) => match (eval_v(x, a), eval_v(y, a)) { (Some(p), Some(q)) => Some(!p || q), _ => None },
        VFormula::Iff(x, y) => match (eval_v(x, a), eval_v(y, a)) { (Some(p), Some(q)) => Some(p == q), _ => None },
    }
}

pub open spec fn all_true(fs: Seq<VFormula>, a: Seq<bool>) -> bool {
    forall|k: int| 0 <= k < fs.len() ==> #[trigger] sem(fs[k], a)
}

pub open spec fn all_wf(fs: Seq<VFormula>, n: nat) -> bool {
    forall|k: int| 0 <= k < fs.len() ==> #[trigger] wf(fs[k], n)
}

/// All formulas true under a (wf assumed).
// `&Vec`, not a slice: the specs read the `Vec` view.
#[allow(clippy::ptr_arg)]
pub fn holds(fs: &Vec<VFormula>, a: &Vec<bool>) -> (r: bool)
    requires all_wf(fs@, a@.len()),
    ensures r == all_true(fs@, a@),
{
    let mut k = 0;
    while k < fs.len()
        invariant
            0 <= k <= fs.len(),
            all_wf(fs@, a@.len()),
            forall|j: int| 0 <= j < k ==> #[trigger] sem(fs@[j], a@),
        decreases fs.len() - k,
    {
        let v = eval_v(&fs[k], a);
        if !v.unwrap() {
            return false;
        }
        k += 1;
    }
    true
}

/// Exhaustive search: is there an extension of the prefix a (positions >= a.len() free, up to n)
/// that makes every formula true? Complete by recursion over the next position.
pub fn exists_model(fs: &Vec<VFormula>, a: &mut Vec<bool>, n: usize) -> (r: bool)
    requires
        old(a)@.len() <= n,
        all_wf(fs@, n as nat),
    ensures
        final(a)@ == old(a)@,
        r == exists|b: Seq<bool>| b.len() == n && b.subrange(0, old(a)@.len() as int) == old(a)@ && #[trigger] all_true(fs@, b),
    decreases n - old(a)@.len(),
{
    if a.len() == n {
        let r = holds(fs, a);
        proof {
            if !r {
                assert forall|b: Seq<bool>| b.len() == n && b.subrange(0, a@.len() as int) == a@ implies !#[trigger] all_true(fs@, b) by {
                    assert(b =~= a@);
                }
            } else {
                assert(a@.subrange(0, a@.len() as int) =~= a@);
            }
        }
        return r;
    }
    let ghost pre = a@;
    a.push(false);
    let r0 = exists_model(fs, a, n);
    a.pop();
    proof { assert(a@ =~= pre); }
    if r0 {
        proof {
            let b = choose|b: Seq<bool>| b.len() == n && b.subrange(0, pre.len() as int + 1) == pre.push(false) && #[trigger] all_true(fs@, b);
            assert(b.subrange(0, pre.len() as int) =~= pre) by { assert(b.subrange(0, pre.len() as int) =~= b.subrange(0, pre.len() as int + 1).subrange(0, pre.len() as int)); }
        }
        return true;
    }
    a.push(true);
    let r1 = exists_model(fs, a, n);
    a.pop();
    proof {
        assert(a@ =~= pre);
        if r1 {
            let b = choose|b: Seq<bool>| b.len() == n && b.subrange(0, pre.len() as int + 1) == pre.push(true) && #[trigger] all_true(fs@, b);
            assert(b.subrange(0, pre.len() as int) =~= pre) by { assert(b.subrange(0, pre.len() as int) =~= b.subrange(0, pre.len() as int + 1).subrange(0, pre.len() as int)); }
        } else {
            assert forall|b: Seq<bool>| b.len() == n && b.subrange(0, pre.len() as int) == pre implies !#[trigger] all_true(fs@, b) by {
                let x = b[pre.len() as int];
                assert(b.subrange(0, pre.len() as int + 1) =~= pre.push(x));
            }
        }
    }
    r1
}

} // verus!
