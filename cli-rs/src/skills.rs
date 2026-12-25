//! Bundled agent guides, embedded at build time from the Python package's
//! `skill_data/`. Keep in sync with `SKILLS` in `src/agent_desmume/cli.py`.

use serde_json::{json, Value};

use crate::args::{Skill, SkillsAction};

const ALL: [Skill; 2] = [Skill::Core, Skill::Reference];

impl Skill {
    fn name(self) -> &'static str {
        match self {
            Skill::Core => "core",
            Skill::Reference => "reference",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Skill::Core => {
                "Quick start, batch, workflows, memory map, limitations. Read this first."
            }
            Skill::Reference => "Every verb, argument, and error field.",
        }
    }

    fn content(self) -> &'static str {
        match self {
            Skill::Core => include_str!("../../src/agent_desmume/skill_data/core.md"),
            Skill::Reference => include_str!("../../src/agent_desmume/skill_data/reference.md"),
        }
    }
}

/// Render the guides as `(plain text, JSON response)`. Never touches the daemon.
pub fn render(action: Option<&SkillsAction>) -> (String, Value) {
    let (text, skills): (String, Vec<Value>) = match action {
        None | Some(SkillsAction::List) => (
            ALL.iter()
                .map(|s| format!("{:<11}{}\n", s.name(), s.description()))
                .collect(),
            ALL.iter()
                .map(|s| json!({"name": s.name(), "description": s.description()}))
                .collect(),
        ),
        Some(SkillsAction::Get { names, full }) => {
            let mut picked: Vec<Skill> = Vec::new();
            for &s in names.iter().chain(full.then_some(&Skill::Reference)) {
                if !picked.contains(&s) {
                    picked.push(s);
                }
            }
            (
                picked
                    .iter()
                    .map(|s| s.content())
                    .collect::<Vec<_>>()
                    .join("\n"),
                picked
                    .iter()
                    .map(|s| json!({"name": s.name(), "content": s.content()}))
                    .collect(),
            )
        }
    };
    (text, json!({"ok": true, "result": {"skills": skills}}))
}
