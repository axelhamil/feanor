use std::io;

use forge_kit::Coded;

use crate::domain::options::ParseError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Arguments(#[from] ParseError),
    #[error("cannot watch for interrupts: {0}")]
    Signals(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Arguments(_) => "INIT_ARGS_USAGE",
            Self::Signals(_) => "INIT_SIGNALS_PROVIDER_FAILURE",
        }
    }
}
