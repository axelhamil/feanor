use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use crate::domain::links::Target;
use crate::domain::markdown::{Link, Markdown};
use crate::domain::model::{Findings, Tree};
use crate::domain::paths::{join, percent_decode};
use crate::error::Error;
use crate::infra::tree::{Kind, kind_of, read};

const MISSING_FILE: &str = "File not found. Check if file exists and path is correct";
const MISSING_FRAGMENT: &str = "Cannot find fragment";

struct Resolver<'a> {
    root: &'a Path,
    markdown: Markdown,
    anchors: HashMap<String, BTreeSet<String>>,
}

impl Resolver<'_> {
    fn problem(&mut self, target: &Target) -> Result<Option<&'static str>, Error> {
        let file = self.root.join(&target.path);
        let kind = kind_of(&file);
        if kind == Kind::Missing {
            return Ok(Some(MISSING_FILE));
        }

        let Some(fragment) = target
            .fragment
            .as_deref()
            .filter(|fragment| !fragment.is_empty())
        else {
            return Ok(None);
        };
        let page = if kind == Kind::Directory {
            let readme = join(&target.path, "README.md");
            if kind_of(&self.root.join(&readme)) != Kind::File {
                return Ok(Some(MISSING_FRAGMENT));
            }
            readme
        } else if file.extension().is_some_and(|ext| ext == "md") {
            target.path.clone()
        } else {
            return Ok(None);
        };

        let anchors = self.anchors_of(&page)?;
        let decoded = percent_decode(fragment);
        let found = [fragment.to_owned(), decoded.to_lowercase(), decoded]
            .iter()
            .any(|candidate| anchors.contains(candidate));
        Ok((!found).then_some(MISSING_FRAGMENT))
    }

    fn anchors_of(&mut self, path: &str) -> Result<&BTreeSet<String>, Error> {
        let anchors = match self.anchors.entry(path.to_owned()) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let text = read(&self.root.join(path))?;
                entry.insert(self.markdown.anchors(&text))
            }
        };
        Ok(anchors)
    }
}

pub(crate) fn check(tree: &Tree, findings: &mut Findings) -> Result<(), Error> {
    let mut resolver = Resolver {
        root: &tree.root,
        markdown: Markdown::new()?,
        anchors: HashMap::new(),
    };

    for page in tree.pages() {
        for Link { target, line } in resolver.markdown.links(&page.text) {
            let Some(target) = Target::parse(page, &target) else {
                continue;
            };
            let Some(reason) = resolver.problem(&target)? else {
                continue;
            };
            let shown = target.display();
            findings.record(
                format!("link {} {shown}", page.path),
                format!("{}:{line}: broken link to {shown} ({reason})", page.path),
            );
        }
    }
    Ok(())
}
