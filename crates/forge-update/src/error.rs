use std::io;

use forge_kit::{Coded, RunError};

use crate::domain::plan::FLAKE_VARIABLE;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{FLAKE_VARIABLE} is not set: give this host a `flake` field to update from")]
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
