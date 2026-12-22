#![expect(clippy::disallowed_methods)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::error::Error;

#[derive(Debug, Default)]
pub(crate) struct Findings(pub(crate) BTreeMap<String, Vec<String>>);

impl Findings {
    pub(crate) fn record(&mut self, key: String, message: String) {
        self.0.entry(key).or_default().push(message);
    }
}

pub(crate) struct Page {
    pub(crate) path: String,
    pub(crate) text: String,
}

pub(crate) struct Tree {
    pub(crate) root: PathBuf,
    pub(crate) readme: Option<Page>,
    pub(crate) docs: Vec<Page>,
    pub(crate) modules: BTreeMap<&'static str, Vec<String>>,
}

impl Tree {
    pub(crate) fn pages(&self) -> impl Iterator<Item = &Page> {
        self.readme.iter().chain(&self.docs)
    }
}

pub(crate) fn compile(pattern: &str) -> Result<fancy_regex::Regex, Error> {
    fancy_regex::Regex::new(pattern).map_err(|source| Error::Pattern {
        pattern: pattern.to_owned(),
        source: Box::new(source),
    })
}
