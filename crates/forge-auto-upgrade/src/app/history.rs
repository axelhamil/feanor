use forge_kit::{Git, Revision};

use crate::domain::decision::History;

pub(crate) struct GitHistory<'a> {
    pub git: &'a Git<'a>,
    pub host: &'a str,
}

impl History for GitHistory<'_> {
    fn carried(&self, commit: &str) -> Option<Revision> {
        let commit: Revision = commit.parse().ok()?;
        let subject = self
            .git
            .quiet(&["log", "-1", "--format=%s", commit.as_str()])
            .ok()?;
        if !subject.succeeded() {
            return None;
        }
        let promotion = format!("deploy {}: checks passed for ", self.host);
        if !subject.line().starts_with(&promotion) {
            return Some(commit);
        }
        let parents = self
            .git
            .loud(&["rev-list", "--parents", "-n", "1", commit.as_str()])
            .ok()?;
        parents.stdout.split_whitespace().last()?.parse().ok()
    }

    fn is_ancestor(&self, ancestor: &Revision, descendant: &Revision) -> bool {
        self.git.is_ancestor(ancestor, descendant).unwrap_or(false)
    }
}
