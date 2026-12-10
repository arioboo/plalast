//! verify: checks a change at several levels before it becomes part of the repo
//! (the static premise "Conservative, in small verified steps").
//!
//! - `pla-verify`                                 every level.
//! - `pla-verify [consistency] [logic] [formal]`  only the given levels.
//!
//! `consistency`: the repo agrees with what is already known: `pla-build --check` and
//!                `pla-lint memory modules`.
//! `logic`:       the Rust code is well formed (`pla-lint rust`: fmt, clippy) and its logic tests
//!                pass (`cargo test`: unit tests, `tests/logic.rs`, `tests/wiring.rs` and
//!                `tests/fantastic.rs`).
//! `formal`:      formal verification: `cargo verus verify` of the `verus!` code (skipped with a
//!                warning where Verus is not installed, see agents/guides/verus.md); then
//!                `lake build` in the Lean project (`config.paths.lean`), after checking that its
//!                generated `Clauses.lean` is the one `plalast::formal::lean` writes now (skipped
//!                with a warning where lake is not installed, see agents/guides/lean.md); then the
//!                star ladder of every rule of AGENTS.md (`plalast::fantastic::stars`: 1 declared,
//!                2 formalized, 3 consistent in its category, 4 consistent with all, 5 certified
//!                by Lean), one line per rule above one star (or at one star with a clause) and a summary. Without lake the stars
//!                stop at 4, and the reason is printed.
//!
//! The last level is human: it lists the changed files for a person to review; it never fails.
//! Still precarious: few proofs, and the formal level is often skipped.

use plalast::fantastic::{stars, Formal, Lean};
use plalast::{cargo, entry_path, exit, lookup, open, run, structure, Findings};
use serde_json::Value;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const LEVELS: [&str; 3] = ["consistency", "logic", "formal"];

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    exit((|| {
        if let Some(bad) = args.iter().find(|a| !LEVELS.contains(&a.as_str())) {
            return Err(format!(
                "unknown level {bad}\nusage: pla-verify [consistency] [logic] [formal]"
            ));
        }
        let want = |level: &str| args.is_empty() || args.iter().any(|a| a == level);
        let (root, cfg) = open()?;
        let mut f = Findings::default();
        if want("consistency") {
            consistency(&root, &mut f)?;
        }
        if want("logic") {
            logic(&root, &mut f)?;
        }
        if want("formal") {
            formal(&root, &cfg, &mut f);
        }
        human(&root);
        Ok(f.finish("pla-verify"))
    })())
}

/// The last 30 lines of a tool's output: enough to see why it failed.
fn tail(out: &str) -> String {
    let lines: Vec<&str> = out.lines().collect();
    lines[lines.len().saturating_sub(30)..].join("\n")
}

/// Runs one check of a level and records an error when it fails.
fn step(root: &Path, f: &mut Findings, level: &str, label: &str, program: &str, args: &[&str]) {
    match run(root, program, args) {
        Ok((true, out)) => {
            // A tool that succeeds may still report warnings ("<tool>: N error(s), M warning(s)"
            // and one `warn ` line each): they must reach the summary, never be hidden.
            let reports_warnings = out.lines().any(|l| {
                l.split_once(" error(s), ")
                    .and_then(|(_, rest)| rest.strip_suffix(" warning(s)"))
                    .and_then(|n| n.parse::<u32>().ok())
                    .is_some_and(|n| n > 0)
            });
            if reports_warnings {
                let lines: Vec<&str> = out.lines().filter(|l| l.starts_with("warn ")).collect();
                f.warn(
                    level,
                    format!("{label} passed with warnings:\n{}", lines.join("\n")),
                );
            } else {
                println!("ok    [{level}] {label}");
            }
        }
        Ok((false, out)) => f.error(level, format!("{label} failed:\n{}", tail(&out))),
        Err(e) => f.error(level, format!("{label}: {e}")),
    }
}

/// pla-build and pla-lint, from the same folder as this binary (built together by cargo).
fn consistency(root: &Path, f: &mut Findings) -> Result<(), String> {
    let me = env::current_exe().map_err(|e| e.to_string())?;
    let dir = me.parent().ok_or("pla-verify has no folder")?;
    let tool = |name: &str| dir.join(name).to_string_lossy().into_owned();
    step(
        root,
        f,
        "consistency",
        "pla-build --check",
        &tool("pla-build"),
        &["--check"],
    );
    step(
        root,
        f,
        "consistency",
        "pla-lint memory modules",
        &tool("pla-lint"),
        &["memory", "modules"],
    );
    Ok(())
}

/// The Rust code is well formed (`pla-lint rust`: fmt and clippy) and its logic tests pass.
fn logic(root: &Path, f: &mut Findings) -> Result<(), String> {
    let me = env::current_exe().map_err(|e| e.to_string())?;
    let lint = me.with_file_name("pla-lint").to_string_lossy().into_owned();
    step(
        root,
        f,
        "logic",
        "pla-lint rust (fmt, clippy)",
        &lint,
        &["rust"],
    );
    step(
        root,
        f,
        "logic",
        "cargo test",
        &cargo(),
        &["test", "--release", "--quiet"],
    );
    Ok(())
}

/// `cargo verus verify`, `lake build` and the star ladder; each skipped level is said.
fn formal(root: &Path, cfg: &Value, f: &mut Findings) {
    let cargo = cargo();
    match run(root, &cargo, &["verus", "--help"]) {
        Ok((true, _)) => step(root, f, "formal", "cargo verus verify", &cargo, &["verus", "verify"]),
        _ => f.warn(
            "formal",
            "cargo-verus is not installed, formal verification skipped (see agents/guides/verus.md)",
        ),
    }
    let lean = lean(root, cfg, f);
    ladder(cfg, &lean);
}

/// What `lake build` says about the Lean project, as the outcome the ladder takes.
fn lean(root: &Path, cfg: &Value, f: &mut Findings) -> Lean {
    let skip = |f: &mut Findings, why: &str| {
        f.warn("formal", why);
        Lean::Skipped(why.to_string())
    };
    let Some(dir) = lookup(cfg, "config.paths.lean").and_then(Value::as_str) else {
        return skip(
            f,
            "no Lean project: config.paths.lean is not set, Lean skipped",
        );
    };
    let dir = root.join(dir);
    if !dir.join("lakefile.toml").exists() {
        return skip(f, "no Lean project: Lean skipped");
    }
    if !matches!(run(&dir, "lake", &["--version"]), Ok((true, _))) {
        return skip(
            f,
            "lake not installed: L9 skipped, max 4 stars (agents/guides/lean.md)",
        );
    }
    let clauses = structure(cfg)
        .iter()
        .find(|e| e["build"].as_str() == Some("lean_clauses"))
        .and_then(|e| entry_path(cfg, e));
    let current = clauses
        .and_then(|p| fs::read_to_string(root.join(p)).ok())
        .is_some_and(|text| text == plalast::formal::lean(cfg));
    if !current {
        let why = "generated Lean is out of date: run pla-build";
        f.error("formal", why);
        return Lean::Failed(why.to_string());
    }
    match run(&dir, "lake", &["build"]) {
        Ok((true, _)) => {
            println!("ok    [formal] lake build");
            let n = plalast::formal::certified_contradictions(&plalast::formal::lean(cfg));
            if n > 0 {
                println!("ok    [formal] contradictions certified in Lean: {n}");
            }
            let text = plalast::formal::lean(cfg);
            let p = plalast::formal::parse_checks(&text);
            if p > 0 {
                println!("ok    [formal] clause parses cross-checked in Lean: {p}");
            }
            Lean::Passed
        }
        Ok((false, out)) => {
            f.error("formal", format!("lake build failed:\n{}", tail(&out)));
            Lean::Failed("lake build failed".to_string())
        }
        Err(e) => {
            f.error("formal", format!("lake build: {e}"));
            Lean::Failed(e)
        }
    }
}

/// One line per rule above one star, and a summary of how many rules sit at each star.
fn ladder(cfg: &Value, lean: &Lean) {
    let all = stars(cfg, lean);
    // A rule at one star is listed too when it has a clause or a union mark (stale or vacuous): its reason matters.
    for s in all
        .iter()
        .filter(|s| s.stars != 1 || s.formal != Formal::None)
    {
        let why = if s.why.is_empty() {
            String::new()
        } else {
            format!(" - {}", s.why)
        };
        let by = match (s.formal, s.stars) {
            (Formal::Union, 5) => " (discharged by the union check)",
            (Formal::Union, _) => " (union mark)",
            _ => "",
        };
        println!(
            "stars [formal] {}/{} {}/5{by}{why}",
            s.category, s.rule, s.stars
        );
    }
    let mut by: BTreeMap<u8, usize> = BTreeMap::new();
    for s in &all {
        *by.entry(s.stars).or_default() += 1;
    }
    let counts: Vec<String> = by
        .iter()
        .rev()
        .map(|(n, c)| format!("{c} at {n}"))
        .collect();
    let state = match lean {
        Lean::Passed => "passed",
        Lean::Failed(_) => "failed",
        Lean::Skipped(_) => "skipped",
    };
    println!(
        "stars [formal] {} rules: {}; Lean: {state}",
        all.len(),
        counts.join(", ")
    );
}

/// The human level: what a person should review before the change is kept.
fn human(root: &Path) {
    let changed = run(root, "git", &["status", "--porcelain"])
        .map(|(_, out)| out.lines().count())
        .unwrap_or(0);
    println!(
        "human [review] {changed} changed file(s): read the diff (git diff) before committing"
    );
}
