use std::io;

use feanor_kit::{Coded, RunError};

use crate::domain::plan::FLAKE_VARIABLE;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "{FLAKE_VARIABLE} is not set: set update.flake in this host to say where it updates from"
    )]
    NoFlake,
    #[error(transparent)]
    Pull(#[from] RunError),
    #[error("cannot run nh: {0}")]
    Switch(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::NoFlake => "UPDATE_FLAKE_NOT_FOUND",
            Self::Pull(error) => error.code(),
            Self::Switch(_) => "UPDATE_SWITCH_PROVIDER_FAILURE",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_maps_to_its_exit() {
        let errors = [
            Error::NoFlake,
            Error::Pull(RunError::TimedOut),
            Error::Switch(io::ErrorKind::NotFound.into()),
        ];

        assert_eq!(
            errors.map(|error| (error.code(), error.exit().code())),
            [
                ("UPDATE_FLAKE_NOT_FOUND", 1),
                ("COMMAND_TIMEOUT_UNAVAILABLE", 1),
                ("UPDATE_SWITCH_PROVIDER_FAILURE", 1),
            ]
        );
    }
}
