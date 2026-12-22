use std::io;

use forge_kit::{Coded, ConfigError};

use crate::app::run::ParseError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot run sudo: {0}")]
    Sudo(#[source] io::Error),
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Arguments(#[from] ParseError),
    #[error("cannot watch for interrupts: {0}")]
    Signals(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Sudo(_) => "INSTALL_SUDO_PROVIDER_FAILURE",
            Self::Config(error) => error.code(),
            Self::Arguments(error) => error.code(),
            Self::Signals(_) => "INSTALL_SIGNALS_PROVIDER_FAILURE",
        }
    }
}
