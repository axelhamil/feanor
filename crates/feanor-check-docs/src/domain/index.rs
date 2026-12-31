use std::collections::BTreeSet;

use crate::domain::model::{Findings, Tree, compile};
use crate::domain::paths::{join, normalize};
use crate::error::Error;

const INDEX: &str = "docs/README.md";

pub(crate) fn check(tree: &Tree, findings: &mut Findings) -> Result<(), Error> {
    let Some(index) = tree.docs.iter().find(|page| page.path == INDEX) else {
        return Ok(());
    };

    let link = compile(r"\]\(([^)#\s]+)")?;
    let indexed: BTreeSet<String> = link
        .captures_iter(&index.text)
        .flatten()
        .filter_map(|captures| captures.get(1))
        .map(|target| normalize(&join("docs", target.as_str())))
        .collect();

    for page in tree.docs.iter().filter(|page| page.path != INDEX) {
        if indexed.contains(&page.path) {
            continue;
        }
        findings.record(
            format!("orphan {}", page.path),
            format!("{}: no link to it in {INDEX}, the docs index", page.path),
        );
    }
    Ok(())
}
