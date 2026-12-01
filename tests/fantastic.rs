//! The 4 fantásticos of this repo's real brain, one by one, through the whole battery of
//! `plalast::fantastic::CHECKS`. A check added to the battery is run here on every category.

use plalast::fantastic::{all, CATEGORIES, CHECKS};
use plalast::load;
use std::path::Path;

#[test]
fn every_category_passes_every_check_of_the_battery() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let categories = all(&cfg);
    assert_eq!(categories.len(), CATEGORIES.len());
    let mut failures = Vec::new();
    for f in &categories {
        assert!(!f.rules.is_empty(), "{} has no rules", f.key);
        for (name, run) in CHECKS {
            for msg in run(&cfg, f) {
                failures.push(format!("{} [{name}]: {msg}", f.key));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_category_has_a_kind() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    for f in all(&cfg) {
        assert!(
            f.kind.is_some(),
            "{} is neither obligatory nor preferential",
            f.key
        );
    }
}

#[test]
fn real_brain_clauses_load() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let clauses = plalast::formal::load_clauses(&cfg).unwrap();
    let got: Vec<(&str, &str)> = clauses
        .iter()
        .map(|c| (c.category, c.rule.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("static_rules", "Single source"),
            ("static_rules", "Write only inside the root"),
            ("static_rules", "Params untouchable, Memory updatable"),
            ("static_rules", "Secrets"),
            ("static_premises", "Conservative, in small verified steps"),
            ("dynamic_premises", "Master architecture"),
        ]
    );
    for c in &clauses {
        let text = plalast::fantastic::get(&cfg, c.category)
            .rules
            .into_iter()
            .find(|r| r.name == c.rule)
            .unwrap()
            .text;
        eprintln!(
            "{} / {}: stored {} computed {}",
            c.category,
            c.rule,
            c.text_hash,
            plalast::formal::text_hash(text)
        );
    }
}

#[test]
fn real_brain_atoms_load() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let atoms = plalast::formal::load_atoms(&cfg).unwrap();
    for (a, p) in [
        ("master_arch", "config.master_arch"),
        ("cycle_behavior", "config.cycle_behavior"),
    ] {
        assert!(
            atoms.params.contains(&(a.to_string(), p.to_string())),
            "{a} -> {p}"
        );
    }
    assert!(atoms.groups.is_empty());
}
