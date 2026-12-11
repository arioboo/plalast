//! The PRD of a task: one self-sufficient document a fresh agent can finish the task from, without
//! asking. A task is a plan of `agents/superpowers/plans/` with a `**Task:** <task>` line; its
//! design is `agents/superpowers/specs/<date>-<task>-design.md`. Both follow a template of fixed
//! headings ([`DESIGN_HEADINGS`], [`PLAN_HEADINGS`]); [`render`] assembles them with the rules of
//! the repo (`config.fantastics`) into `agents/superpowers/prds/PRD_<task>.md`, which `pla-build`
//! writes and `pla-build --check` compares.

use crate::fantastic::{entries, formula_line};
use crate::{config, strings};
use serde_json::Value;
use std::fs;
use std::path::Path;

/// Folder of the plans, relative to the root.
pub const PLANS_DIR: &str = "agents/superpowers/plans";
/// Folder of the designs, relative to the root.
pub const SPECS_DIR: &str = "agents/superpowers/specs";
/// Folder of the generated PRDs, relative to the root.
pub const PRDS_DIR: &str = "agents/superpowers/prds";

/// Headings a design must have.
pub const DESIGN_HEADINGS: [&str; 7] = [
    "Context and why",
    "Goals",
    "Non-goals",
    "Anti-goals",
    "Decisions (do not ask)",
    "Constraints",
    "Approaches",
];

/// Headings a plan must have.
pub const PLAN_HEADINGS: [&str; 5] = [
    "Global Constraints",
    "Tasks",
    "Acceptance Criteria",
    "When Blocked",
    "Delivery",
];

/// The sentence every PRD ends with.
pub const CLOSING: &str = "The PRD is an alternative way of working: if the flow of design + plan with subagents fails, only the PRD is handed to an agent, and it must be able to complete the task without asking.";

/// The design and the plan of one task: their paths relative to the root and their texts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Docs {
    pub task: String,
    pub design_path: String,
    pub plan_path: String,
    pub design: String,
    pub plan: String,
}

/// The value of a `**<key>:** value` line, trimmed; None when there is none.
#[must_use]
pub fn field(text: &str, key: &str) -> Option<String> {
    let prefix = format!("**{key}:**");
    text.lines()
        .find_map(|l| l.trim().strip_prefix(prefix.as_str()))
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// The path of a PRD, relative to the root.
#[must_use]
pub fn prd_path(task: &str) -> String {
    format!("{PRDS_DIR}/PRD_{task}.md")
}

fn md_files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.ends_with(".md") && !n.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Every task of the repo at `root`: the plans with a `**Task:**` line, each with its design,
/// sorted by task.
///
/// # Errors
/// A plan whose task has no design, a task declared by two plans or by two designs, a task name
/// that is not kebab-case, or a file that cannot be read.
pub fn find(root: &Path) -> Result<Vec<Docs>, String> {
    let specs = md_files(&root.join(SPECS_DIR));
    let mut out: Vec<Docs> = Vec::new();
    for name in md_files(&root.join(PLANS_DIR)) {
        let plan_path = format!("{PLANS_DIR}/{name}");
        let plan =
            fs::read_to_string(root.join(&plan_path)).map_err(|e| format!("{plan_path}: {e}"))?;
        let Some(task) = field(&plan, "Task") else {
            continue;
        };
        if !task.split('-').all(|w| {
            !w.is_empty()
                && w.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        }) {
            return Err(format!(
                "{plan_path}: task `{task}` must be kebab-case (the branch is feat/<task>)"
            ));
        }
        if out.iter().any(|d| d.task == task) {
            return Err(format!(
                "{plan_path}: task `{task}` is declared by another plan too"
            ));
        }
        let suffix = format!("-{task}-design.md");
        let found: Vec<&String> = specs.iter().filter(|s| s.ends_with(&suffix)).collect();
        let design_name = match found.as_slice() {
            [one] => (*one).clone(),
            [] => {
                return Err(format!(
                    "{plan_path}: task `{task}` has no design {SPECS_DIR}/<date>{suffix}"
                ))
            }
            _ => {
                return Err(format!(
                    "{plan_path}: task `{task}` has more than one design"
                ))
            }
        };
        let design_path = format!("{SPECS_DIR}/{design_name}");
        let design = fs::read_to_string(root.join(&design_path))
            .map_err(|e| format!("{design_path}: {e}"))?;
        out.push(Docs {
            task,
            design_path,
            plan_path,
            design,
            plan,
        });
    }
    out.sort_by(|a, b| a.task.cmp(&b.task));
    Ok(out)
}

/// The body under the line `## heading`, up to the next `## ` heading, trimmed; None when the
/// heading is absent.
#[must_use]
pub fn section(text: &str, heading: &str) -> Option<String> {
    let title = format!("## {heading}");
    let mut lines = text.lines().skip_while(|l| l.trim_end() != title);
    lines.next()?;
    let body: Vec<&str> = lines.take_while(|l| !l.starts_with("## ")).collect();
    Some(body.join("\n").trim().to_string())
}

/// The headings of `headings` that `text` lacks, in order.
#[must_use]
pub fn missing(text: &str, headings: &[&str]) -> Vec<String> {
    headings
        .iter()
        .filter(|h| section(text, h).is_none())
        .map(|h| (*h).to_string())
        .collect()
}

/// The PRD of one task.
///
/// # Errors
/// A required heading missing from the design or the plan, or a `**Preferential:**` id that is
/// not a preferential fantastic.
pub fn render(cfg: &Value, d: &Docs) -> Result<String, String> {
    let mut errs = Vec::new();
    for h in missing(&d.design, &DESIGN_HEADINGS) {
        errs.push(format!("{}: missing heading `## {h}`", d.design_path));
    }
    for h in missing(&d.plan, &PLAN_HEADINGS) {
        errs.push(format!("{}: missing heading `## {h}`", d.plan_path));
    }
    let obligatory = strings(config(cfg), "obligatory");
    let preferential = strings(config(cfg), "preferential");
    let named: Vec<String> = field(&d.plan, "Preferential")
        .map(|v| {
            v.split(',')
                .map(|x| x.trim().trim_matches('`').to_string())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let all = entries(cfg);
    for id in &named {
        match all.iter().find(|e| e.id == id) {
            None => errs.push(format!(
                "{}: `{id}` in **Preferential:** is not a fantastic",
                d.plan_path
            )),
            Some(e) if !preferential.iter().any(|t| t == e.kind) => errs.push(format!(
                "{}: `{id}` in **Preferential:** is not preferential (type `{}`)",
                d.plan_path, e.kind
            )),
            Some(_) => {}
        }
    }
    if !errs.is_empty() {
        return Err(errs.join("\n"));
    }
    let sec = |text: &str, h: &str| section(text, h).unwrap_or_default();
    let rules: Vec<String> = all
        .iter()
        .filter(|e| obligatory.iter().any(|t| t == e.kind) || named.iter().any(|n| n == e.id))
        .map(|e| format!("- {}{}", e.explanation, formula_line(e.proposition)))
        .collect();
    let title = d
        .design
        .lines()
        .find_map(|l| l.strip_prefix("# "))
        .map_or(d.task.as_str(), |t| t.trim().trim_end_matches(": design"));
    let parts = [
        format!("# PRD: {title}"),
        format!(
            "> Generated by `pla-build` from the design `{}`, the plan `{}` and the fantastics of the memory (`config.fantastics`); never edit it by hand: change the design or the plan and run `pla-build`.",
            d.design_path, d.plan_path
        ),
        format!("**Task:** {} (branch `feat/{}`)", d.task, d.task),
        format!("## Context and why\n\n{}", sec(&d.design, "Context and why")),
        format!("## Goals\n\n{}", sec(&d.design, "Goals")),
        format!("## Non-goals\n\n{}", sec(&d.design, "Non-goals")),
        format!("## Anti-goals\n\n{}", sec(&d.design, "Anti-goals")),
        format!("## Decisions (do not ask)\n\n{}", sec(&d.design, "Decisions (do not ask)")),
        format!(
            "## Rules of the repo\n\nThese rules bind the work; each line under a rule is the rule in logic (`!` not, `&` and, `|` or, `->` if … then).\n\n{}",
            rules.join("\n")
        ),
        format!(
            "## Constraints\n\n{}\n\n{}",
            sec(&d.design, "Constraints"),
            sec(&d.plan, "Global Constraints")
        ),
        format!("## Steps\n\n{}", sec(&d.plan, "Tasks")),
        format!("## Acceptance criteria\n\n{}", sec(&d.plan, "Acceptance Criteria")),
        format!("## When blocked\n\n{}", sec(&d.plan, "When Blocked")),
        format!("## Delivery\n\n{}", sec(&d.plan, "Delivery")),
        format!("---\n\n{CLOSING}"),
    ];
    Ok(parts.join("\n\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn design() -> String {
        let mut s = String::from("# Thing: design\n\n**Task:** thing\n\n");
        for h in DESIGN_HEADINGS {
            s.push_str(&format!("## {h}\n\nbody of {h}.\n\n"));
        }
        s
    }

    fn plan(preferential: &str) -> String {
        let mut s =
            format!("# Thing: plan\n\n**Task:** thing\n\n**Preferential:** {preferential}\n\n");
        for h in PLAN_HEADINGS {
            s.push_str(&format!("## {h}\n\nbody of {h}.\n\n"));
            if h == "Tasks" {
                s.push_str("### Task 1: do it\n\n- [ ] step\n\n");
            }
        }
        s
    }

    fn brain() -> Value {
        let f = |order: u64, kind: &str, prop: &str, text: &str| {
            json!({"order": order, "type": kind, "proposition": prop, "explanation": text,
                   "notes": "", "text_hash": "0123456789abcdef"})
        };
        json!({"config": {
            "obligatory": ["static_rule"],
            "preferential": ["preference"],
            "fantastics": {
                "alpha": f(101, "static_rule", "x", "Alpha: always."),
                "pref-one": f(501, "preference", "y", "Pref one: maybe."),
                "pref-two": f(502, "preference", "z", "Pref two: other.")
            }
        }})
    }

    fn docs(preferential: &str) -> Docs {
        Docs {
            task: "thing".into(),
            design_path: "agents/superpowers/specs/2026-01-01-thing-design.md".into(),
            plan_path: "agents/superpowers/plans/2026-01-01-thing.md".into(),
            design: design(),
            plan: plan(preferential),
        }
    }

    #[test]
    fn section_takes_the_body_up_to_the_next_heading() {
        let t = "# T\n\n## A\n\none\n\n### sub\n\ntwo\n\n## B\n\nthree\n";
        assert_eq!(section(t, "A").as_deref(), Some("one\n\n### sub\n\ntwo"));
        assert_eq!(section(t, "B").as_deref(), Some("three"));
        assert_eq!(section(t, "C"), None);
        assert_eq!(field("x\n**Task:** abc \n", "Task").as_deref(), Some("abc"));
    }

    #[test]
    fn missing_lists_absent_headings() {
        assert!(missing(&design(), &DESIGN_HEADINGS).is_empty());
        let cut = design().replace("## Anti-goals", "## Antigoals");
        assert_eq!(missing(&cut, &DESIGN_HEADINGS), ["Anti-goals"]);
    }

    #[test]
    fn render_has_every_part_in_order() {
        let out = render(&brain(), &docs("pref-one")).unwrap();
        let order = [
            "# PRD: Thing",
            "**Task:** thing (branch `feat/thing`)",
            "## Context and why\n\nbody of Context and why.",
            "## Goals",
            "## Non-goals",
            "## Anti-goals",
            "## Decisions (do not ask)",
            "## Rules of the repo",
            "- Alpha: always.\n  Formula: `x`",
            "- Pref one: maybe.\n  Formula: `y`",
            "## Constraints\n\nbody of Constraints.\n\nbody of Global Constraints.",
            "## Steps\n\nbody of Tasks.\n\n### Task 1: do it",
            "## Acceptance criteria",
            "## When blocked",
            "## Delivery",
        ];
        let mut at = 0;
        for part in order {
            let i = out[at..]
                .find(part)
                .unwrap_or_else(|| panic!("missing or out of order: {part}\n{out}"));
            at += i + part.len();
        }
        assert!(!out.contains("Pref two"), "{out}");
        assert!(out.trim_end().ends_with(CLOSING), "{out}");
    }

    #[test]
    fn render_rejects_unknown_preferential() {
        let e = render(&brain(), &docs("nope")).unwrap_err();
        assert!(e.contains("`nope`") && e.contains("not a fantastic"), "{e}");
        let e = render(&brain(), &docs("alpha")).unwrap_err();
        assert!(
            e.contains("`alpha`") && e.contains("not preferential"),
            "{e}"
        );
        let mut d = docs("");
        d.plan = d.plan.replace("## Delivery", "## Deliver");
        let e = render(&brain(), &d).unwrap_err();
        assert!(e.contains("missing heading `## Delivery`"), "{e}");
    }

    #[test]
    fn find_pairs_plans_with_their_designs() {
        let root = std::env::temp_dir().join(format!("plalast-prd-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(PLANS_DIR)).unwrap();
        fs::create_dir_all(root.join(SPECS_DIR)).unwrap();
        fs::write(
            root.join(PLANS_DIR).join("2026-01-01-old.md"),
            "# no task line\n",
        )
        .unwrap();
        fs::write(root.join(PLANS_DIR).join("2026-01-01-thing.md"), plan("")).unwrap();
        let e = find(&root).unwrap_err();
        assert!(
            e.contains("no design") && e.contains("-thing-design.md"),
            "{e}"
        );
        fs::write(
            root.join(SPECS_DIR).join("2026-01-01-thing-design.md"),
            design(),
        )
        .unwrap();
        let got = find(&root).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].task, "thing");
        assert_eq!(
            got[0].design_path,
            "agents/superpowers/specs/2026-01-01-thing-design.md"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
