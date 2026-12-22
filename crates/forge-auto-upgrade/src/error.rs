use std::io;
use std::path::PathBuf;

use forge_kit::{Coded, ConfigError, PatternInvalid};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("git {0} failed")]
    Git(String),
    #[error(transparent)]
    Pattern(#[from] PatternInvalid),
    #[error("cannot {action} {}: {source}", path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Config(error) => error.code(),
            Self::Git(_) => "AUTO_UPGRADE_GIT_PROVIDER_FAILURE",
            Self::Pattern(error) => error.code(),
            Self::Io { .. } => "AUTO_UPGRADE_STATE_PROVIDER_FAILURE",
        }
    }
}
