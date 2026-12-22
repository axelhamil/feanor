use std::io;
use std::path::PathBuf;

use forge_kit::Coded;

#[derive(Debug, thiserror::Error)]
pub enum CheckDocsError {
    #[error("cannot open the root {path}: {source}")]
    Root {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot list {path}: {source}")]
    Walk {
        path: PathBuf,
        #[source]
        source: walkdir::Error,
    },
    #[error("invalid pattern {pattern}: {source}")]
    Pattern {
        pattern: String,
        #[source]
        source: Box<fancy_regex::Error>,
    },
}

impl Coded for CheckDocsError {
    fn code(&self) -> &'static str {
        match self {
            Self::Root { .. } => "CHECK_DOCS_ROOT_PROVIDER_FAILURE",
            Self::Read { .. } => "CHECK_DOCS_READ_PROVIDER_FAILURE",
            Self::Walk { .. } => "CHECK_DOCS_LIST_PROVIDER_FAILURE",
            Self::Pattern { .. } => "CHECK_DOCS_PATTERN_INVALID",
        }
    }
}
