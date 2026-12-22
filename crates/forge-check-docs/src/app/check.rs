use std::collections::BTreeSet;
use std::path::Path;

use crate::app::links;
use crate::domain::model::{Findings, Tree};
use crate::domain::{index, names, sections};
use crate::error::Error;
use crate::infra::tree::read_pending;

pub(crate) const PENDING_FILE: &str = "modules/flake/docs/pending.txt";

#[derive(Debug)]
pub struct Outcome {
    pub problems: Vec<String>,
    pub pending: usize,
}

impl Outcome {
    #[must_use]
    pub fn passed(&self) -> bool {
        self.problems.is_empty()
    }

    #[must_use]
    pub fn summary(&self) -> String {
        if self.passed() {
            return format!(
                "check-docs: docs pass, {} pending entries in {PENDING_FILE}",
                self.pending
            );
        }
        format!(
            "check-docs: {} problem(s); a known violation waiting for its fix goes in {PENDING_FILE} as \"<rule> <what>\"",
            self.problems.len()
        )
    }

    #[must_use]
    pub fn report(&self) -> String {
        let mut lines = self.problems.clone();
        lines.push(self.summary());
        lines.join("\n") + "\n"
    }
}

pub fn run(root: &Path) -> Result<Outcome, Error> {
    let tree = Tree::load(root)?;
    let mut findings = Findings::default();

    links::check(&tree, &mut findings)?;
    index::check(&tree, &mut findings)?;
    names::check(&tree, &mut findings)?;
    sections::check(&tree, &mut findings);

    let pending = read_pending(&tree.root)?;
    Ok(judge(&findings, &pending))
}

fn judge(findings: &Findings, pending: &BTreeSet<String>) -> Outcome {
    let unexpected = findings
        .0
        .iter()
        .filter(|(key, _)| !pending.contains(*key))
        .map(|(key, messages)| format!("{} [{key}]", messages.join("\n")));

    let stale = pending
        .iter()
        .filter(|entry| !findings.0.contains_key(*entry))
        .map(|entry| format!("{PENDING_FILE}: \"{entry}\" no longer fails: remove its line"));

    Outcome {
        problems: unexpected.chain(stale).collect(),
        pending: pending.len(),
    }
}
