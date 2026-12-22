use std::io;

use forge_kit::{Coded, ConfigError, Exit};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sync(ConfigError),
    #[error(transparent)]
    BesideWindows(ConfigError),
    #[error("cannot watch for interrupts: {0}")]
    Signals(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Sync(error) | Self::BesideWindows(error) => error.code(),
            Self::Signals(_) => "DUAL_BOOT_SIGNALS_PROVIDER_FAILURE",
        }
    }

    fn exit(&self) -> Exit {
        match self {
            Self::Sync(_) => Exit::Success,
            Self::BesideWindows(_) | Self::Signals(_) => Exit::of_code(self.code()),
        }
    }
}
