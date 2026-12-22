use std::io;

use forge_kit::{Coded, ConfigError};

use crate::app::tpm2::Unready;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Unready(#[from] Unready),
    #[error("cannot watch for signals: {0}")]
    Signals(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Config(error) => error.code(),
            Self::Unready(_) => "ENROLL_HOST_UNAVAILABLE",
            Self::Signals(_) => "ENROLL_SIGNALS_PROVIDER_FAILURE",
        }
    }
}
