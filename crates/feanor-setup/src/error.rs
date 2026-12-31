use std::io;

use feanor_kit::interrupt::Interrupted;
use feanor_kit::{Coded, ConfigError, Exit, InteractError, ProviderFailure, RunError};

pub type BoundFailure = Box<dyn Coded>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot run sudo: {0}")]
    Sudo(#[source] io::Error),
    #[error("feanor setup takes no argument: it asks for everything")]
    Arguments,
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("cannot watch for interrupts: {0}")]
    Signals(#[source] io::Error),
    #[error("cannot use this terminal: {0}")]
    Terminal(#[source] io::Error),
    #[error(
        "this machine has {found} MiB of memory and this install needs {needed} MiB. Nothing was changed."
    )]
    Memory { found: u64, needed: u64 },
    #[error("no Internet: {0} does not answer.")]
    Offline(String),
    #[error("{0}")]
    NotStarted(#[source] RunError),
    #[error("cannot follow {program}: {source}")]
    NotFollowed {
        program: String,
        #[source]
        source: io::Error,
    },
    #[error("{program} failed.\n{output}")]
    CommandFailed { program: String, output: String },
    #[error("cannot read what the configuration says of itself: {0}")]
    Evaluated(#[source] serde_json::Error),
    #[error("{0} is not an account of the installed system.")]
    NoAccount(String),
    #[error("{0}")]
    Bound(BoundFailure),
    #[error(transparent)]
    System(#[from] ProviderFailure),
    #[error(transparent)]
    Interrupted(#[from] Interrupted),
}

impl From<InteractError> for Error {
    fn from(error: InteractError) -> Self {
        match error {
            InteractError::Interrupted(interrupted) => Self::Interrupted(interrupted),
            InteractError::Closed => Self::Terminal(io::ErrorKind::UnexpectedEof.into()),
            InteractError::Io(error) => Self::Terminal(error),
        }
    }
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Sudo(_) => "SETUP_SUDO_PROVIDER_FAILURE",
            Self::Arguments => "SETUP_ARGS_USAGE",
            Self::Config(error) => error.code(),
            Self::Signals(_) => "SETUP_SIGNALS_PROVIDER_FAILURE",
            Self::Terminal(_) => "SETUP_TERMINAL_PROVIDER_FAILURE",
            Self::Memory { .. } => "SETUP_MEMORY_REFUSED",
            Self::Offline(_) => "SETUP_NETWORK_UNAVAILABLE",
            Self::NotStarted(_) | Self::NotFollowed { .. } => "SETUP_STEP_PROVIDER_FAILURE",
            Self::CommandFailed { .. } => "SETUP_STEP_CHILD_FAILED",
            Self::Evaluated(_) => "SETUP_EVALUATION_INVALID",
            Self::NoAccount(_) => "SETUP_ACCOUNT_NOT_FOUND",
            Self::Bound(error) => error.code(),
            Self::System(failure) => failure.code(),
            Self::Interrupted(interrupted) => interrupted.code(),
        }
    }

    fn exit(&self) -> Exit {
        match self {
            Self::Bound(error) => error.exit(),
            Self::Interrupted(interrupted) => interrupted.exit(),
            _ => Exit::of_code(self.code()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failure() -> io::Error {
        io::ErrorKind::Other.into()
    }

    #[test]
    fn every_code_maps_to_its_exit() {
        let program = || "nix".to_owned();
        for (error, code, exit) in [
            (Error::Sudo(failure()), "SETUP_SUDO_PROVIDER_FAILURE", 1),
            (Error::Arguments, "SETUP_ARGS_USAGE", 2),
            (
                Error::Signals(failure()),
                "SETUP_SIGNALS_PROVIDER_FAILURE",
                1,
            ),
            (
                InteractError::Closed.into(),
                "SETUP_TERMINAL_PROVIDER_FAILURE",
                1,
            ),
            (
                Error::Memory {
                    found: 1,
                    needed: 2,
                },
                "SETUP_MEMORY_REFUSED",
                1,
            ),
            (Error::Offline(program()), "SETUP_NETWORK_UNAVAILABLE", 1),
            (
                Error::NotStarted(RunError::TimedOut),
                "SETUP_STEP_PROVIDER_FAILURE",
                1,
            ),
            (
                Error::CommandFailed {
                    program: program(),
                    output: String::new(),
                },
                "SETUP_STEP_CHILD_FAILED",
                1,
            ),
            (Error::NoAccount(program()), "SETUP_ACCOUNT_NOT_FOUND", 1),
            (
                Error::Bound(Box::new(Interrupted(2))),
                "SIGNAL_INTERRUPTED",
                130,
            ),
            (Interrupted(15).into(), "SIGNAL_INTERRUPTED", 143),
        ] {
            assert_eq!((error.code(), error.exit().code()), (code, exit));
        }
    }
}
