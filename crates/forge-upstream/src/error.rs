use forge_kit::Coded;

use crate::app::run::ParseError;
use crate::app::sync::Failed;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Arguments(#[from] ParseError),
    #[error(transparent)]
    Sync(#[from] Failed),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Arguments(_) => "UPSTREAM_ARGS_USAGE",
            Self::Sync(_) => "UPSTREAM_SYNC_REFUSED",
        }
    }
}
