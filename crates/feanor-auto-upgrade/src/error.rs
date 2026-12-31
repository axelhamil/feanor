use std::path::PathBuf;

use feanor_contracts::auto_upgrade::urls::UrlsInvalid;
use feanor_kit::{Coded, ConfigError, ProviderFailure, RunError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("git init {} failed", repo.display())]
    InitRepository {
        repo: PathBuf,
        #[source]
        source: Option<RunError>,
    },
    #[error("git rev-parse {reference} failed")]
    ReadCandidate {
        reference: String,
        #[source]
        source: Option<RunError>,
    },
    #[error(transparent)]
    Urls(#[from] UrlsInvalid),
    #[error(transparent)]
    Provider(#[from] ProviderFailure),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Config(error) => error.code(),
            Self::InitRepository { .. } => "AUTO_UPGRADE_REPOSITORY_PROVIDER_FAILURE",
            Self::ReadCandidate { .. } => "AUTO_UPGRADE_CANDIDATE_PROVIDER_FAILURE",
            Self::Urls(error) => error.code(),
            Self::Provider(_) => "AUTO_UPGRADE_SYSTEM_PROVIDER_FAILURE",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use feanor_kit::Pattern;

    use super::*;

    #[test]
    fn every_code_maps_to_its_exit() {
        let errors = [
            Error::Config(ConfigError::Unset {
                variable: "CONFIG",
                hint: "set it",
            }),
            Error::InitRepository {
                repo: PathBuf::from("/state/repo"),
                source: None,
            },
            Error::ReadCandidate {
                reference: "refs/candidates/0".to_owned(),
                source: Some(RunError::TimedOut),
            },
            Error::Urls(Pattern::new("(").is_match("").unwrap_err().into()),
            Error::Provider(ProviderFailure {
                action: "lock",
                path: PathBuf::from("/state/lock"),
                source: io::ErrorKind::Other.into(),
            }),
        ];

        assert_eq!(
            errors.map(|error| (error.code(), error.exit().code())),
            [
                ("SETTINGS_PATH_NOT_FOUND", 1),
                ("AUTO_UPGRADE_REPOSITORY_PROVIDER_FAILURE", 1),
                ("AUTO_UPGRADE_CANDIDATE_PROVIDER_FAILURE", 1),
                ("PATTERN_INVALID", 1),
                ("AUTO_UPGRADE_SYSTEM_PROVIDER_FAILURE", 1),
            ]
        );
    }
}
