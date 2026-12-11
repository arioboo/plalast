//! The 4 fantásticos of this repo's real brain, one by one, through the whole battery of
//! `plalast::fantastic::CHECKS`. A check added to the battery is run here on every category.

use plalast::fantastic::{all, stars, Lean, CATEGORIES, CHECKS};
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
            ("static_premises", "Only one brain"),
            ("static_premises", "Only migrate UP!"),
            ("static_premises", "One folder for every assistant"),
            ("static_premises", "Specific formats"),
            ("static_premises", "No duplication"),
            ("static_premises", "Open source"),
            ("static_premises", "Pareto rule"),
            ("static_premises", "Conservative, in small verified steps"),
            ("static_premises", "Lean memory"),
            ("dynamic_premises", "Master architecture"),
            ("dynamic_premises", "Superpowers workflow"),
            ("dynamic_premises", "Memory level"),
            ("dynamic_premises", "Write order"),
            ("dynamic_premises", "Problem-first"),
            (
                "dynamic_premises",
                "Better deterministic and explained than interpreted"
            ),
            ("dynamic_premises", "Rust-only"),
            ("dynamic_premises", "Pure calculator"),
            ("dynamic_premises", "Verification (precarious, growing)"),
            ("good_practices", "Interruptor"),
            ("good_practices", "Changes"),
            ("good_practices", "Log"),
            ("good_practices", "Zettelkasten markdown spirit"),
            ("good_practices", "Where things go"),
            ("preferences", "Formal verification"),
            ("preferences", "Languages"),
        ]
    );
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

#[test]
fn real_brain_union_is_consistent() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(
        plalast::formal::union_consistent(&cfg),
        Vec::<String>::new()
    );
}

#[test]
fn real_brain_configs() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let atoms = plalast::formal::load_atoms(&cfg).unwrap();
    let clauses = plalast::formal::load_clauses(&cfg).unwrap();
    let want: Vec<plalast::formal::Assignment> = [(false, false), (false, true), (true, true)]
        .iter()
        .map(|(c, m)| {
            [
                ("cycle_behavior".to_string(), *c),
                ("master_arch".to_string(), *m),
            ]
            .into_iter()
            .collect()
        })
        .collect();
    assert_eq!(plalast::formal::configs(&atoms, &clauses), want);
}

#[test]
fn real_brain_warnings() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let total = plalast::fantastic::rules(&cfg).len();
    let w = plalast::formal::warnings(&cfg);
    let all = w.join("\n");
    assert!(!all.contains("formal coverage"), "{all}");
    assert!(!all.contains("[clause-stale]"), "{all}");
    assert_eq!(plalast::formal::coverage(&cfg), (29, 1, total));
    assert!(!all.contains("union-consistent adds nothing"), "{all}");
    for bad in ["is forced to", "are outside", "no clause uses it"] {
        assert!(!all.contains(bad), "{bad}: {all}");
    }
}

const FORMALIZED: [&str; 30] = [
    "Single source",
    "Write only inside the root",
    "Params untouchable, Memory updatable",
    "Secrets",
    "Only one brain",
    "No duplication",
    "Open source",
    "Specific formats",
    "Conservative, in small verified steps",
    "Master architecture",
    "Superpowers workflow",
    "Write order",
    "Rust-only",
    "Verification (precarious, growing)",
    "Changes",
    "Only migrate UP!",
    "One folder for every assistant",
    "Lean memory",
    "Memory level",
    "Problem-first",
    "Better deterministic and explained than interpreted",
    "Pure calculator",
    "Interruptor",
    "Log",
    "Zettelkasten markdown spirit",
    "Where things go",
    "Languages",
    "All-to-all compatible",
    "Pareto rule",
    "Formal verification",
];

#[test]
fn real_brain_stars_without_lean_stop_at_four() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let skipped = Lean::Skipped("lake not installed".to_string());
    let s = stars(&cfg, &skipped);
    assert_eq!(s.len(), plalast::fantastic::rules(&cfg).len());
    for r in &s {
        let want = if FORMALIZED.contains(&r.rule) { 4 } else { 1 };
        assert_eq!(r.stars, want, "{}/{}: {}", r.category, r.rule, r.why);
    }
    assert_eq!(s.iter().filter(|r| r.stars == 4).count(), 30);
    assert_eq!(s.iter().filter(|r| r.stars == 1).count(), s.len() - 30);
}

#[test]
fn real_brain_stars_with_lean_passed_reach_five() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let s = stars(&cfg, &Lean::Passed);
    for r in &s {
        let want = if FORMALIZED.contains(&r.rule) { 5 } else { 1 };
        assert_eq!(r.stars, want, "{}/{}: {}", r.category, r.rule, r.why);
    }
}

/// The clauses of the premises with the TypeScript decision applied: a kept TypeScript web UI
/// is allowed, so the premises hold together. With the old Specific formats it was not.
fn premise_formulas(specific: Option<&str>) -> Vec<plalast::formal::Formula> {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    plalast::formal::load_clauses(&cfg)
        .unwrap()
        .into_iter()
        .filter(|c| matches!(c.category, "static_premises" | "dynamic_premises"))
        .map(|c| match (specific, c.rule.as_str()) {
            (Some(old), "Specific formats") => plalast::formal::parse(old).unwrap(),
            _ => c.formula,
        })
        .collect()
}

#[test]
fn typescript_ui_conflict_stays_resolved() {
    let fixed: plalast::formal::Assignment = [
        ("other_lang_code_kept".to_string(), true),
        ("web_ui_typescript".to_string(), true),
    ]
    .into_iter()
    .collect();
    assert!(plalast::formal::solve(&premise_formulas(None), &fixed).is_some());
    let old = premise_formulas(Some("other_lang_code_kept -> thin_bash_launcher"));
    assert!(plalast::formal::solve(&old, &fixed).is_none());
}

/// In the union of all the clauses, the Interruptor clause alone forbids an interruptor change
/// the user did not ask for, and the asked case has a model. Params untouchable, by itself,
/// forbids an agent changing params without the user asking.
#[test]
fn params_changes_need_the_user() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let all: Vec<plalast::formal::Formula> = plalast::formal::load_clauses(&cfg)
        .unwrap()
        .into_iter()
        .map(|c| c.formula)
        .collect();
    let fixed = |changed: &str, asked: bool| -> plalast::formal::Assignment {
        [
            (changed.to_string(), true),
            ("user_asked_params_change".to_string(), asked),
        ]
        .into_iter()
        .collect()
    };
    for changed in ["interruptor_changed", "agent_changes_params"] {
        assert!(plalast::formal::solve(&all, &fixed(changed, false)).is_none());
        assert!(plalast::formal::solve(&all, &fixed(changed, true)).is_some());
    }
}

/// Tripwire: the only rule discharged by the union check. Adding another must be a decision.
#[test]
fn real_brain_discharges_only_all_to_all_compatible() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let got: Vec<(&str, String)> = plalast::formal::discharged(&cfg)
        .into_iter()
        .map(|d| (d.category, d.rule))
        .collect();
    assert_eq!(
        got,
        [("dynamic_premises", "All-to-all compatible".to_string())]
    );
}

#[test]
fn real_brain_clauses_are_cross_checked_in_lean() {
    let cfg = load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let clauses = plalast::formal::load_clauses(&cfg).unwrap().len();
    let text = plalast::formal::lean(&cfg);
    assert_eq!(plalast::formal::parse_checks(&text), clauses);
}
