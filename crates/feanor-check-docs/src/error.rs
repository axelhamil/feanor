use std::io;
use std::path::PathBuf;

use feanor_kit::Coded;

#[derive(Debug, thiserror::Error)]
pub enum Error {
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

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Root { .. } => "CHECK_DOCS_ROOT_PROVIDER_FAILURE",
            Self::Read { .. } => "CHECK_DOCS_READ_PROVIDER_FAILURE",
            Self::Walk { .. } => "CHECK_DOCS_LIST_PROVIDER_FAILURE",
            Self::Pattern { .. } => "CHECK_DOCS_PATTERN_INVALID",
        }
    }
}

#[cfg(test)]
mod tests {
    use walkdir::WalkDir;

    use super::*;
    use crate::domain::model::compile;

    #[test]
    fn every_code_maps_to_its_exit() {
        let path = PathBuf::from("/nonexistent");
        let unlisted = WalkDir::new(&path).into_iter().find_map(Result::err);
        let errors = [
            Error::Root {
                path: path.clone(),
                source: io::ErrorKind::NotFound.into(),
            },
            Error::Read {
                path: path.clone(),
                source: io::ErrorKind::NotFound.into(),
            },
            Error::Walk {
                path,
                source: unlisted.unwrap(),
            },
            compile("(").unwrap_err(),
        ];

        assert_eq!(
            errors.map(|error| (error.code(), error.exit().code())),
            [
                ("CHECK_DOCS_ROOT_PROVIDER_FAILURE", 1),
                ("CHECK_DOCS_READ_PROVIDER_FAILURE", 1),
                ("CHECK_DOCS_LIST_PROVIDER_FAILURE", 1),
                ("CHECK_DOCS_PATTERN_INVALID", 1),
            ]
        );
    }
}
