use std::io;

use feanor_kit::os::luks::LuksError;
use feanor_kit::{Coded, ConfigError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("this host has nothing to enroll: it needs the disk and secure-boot features")]
    NothingToEnroll,
    #[error("RUNTIME_DIRECTORY is not set: run it through the tpm2-enroll service")]
    NoRuntimeDirectory,
    #[error("cannot watch for signals: {0}")]
    Signals(#[source] io::Error),
    #[error(transparent)]
    Header(#[from] LuksError),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Config(error) => error.code(),
            Self::NothingToEnroll => "ENROLL_HOST_UNAVAILABLE",
            Self::NoRuntimeDirectory => "ENROLL_RUNTIME_DIRECTORY_NOT_FOUND",
            Self::Signals(_) => "ENROLL_SIGNALS_PROVIDER_FAILURE",
            Self::Header(_) => "ENROLL_HEADER_PROVIDER_FAILURE",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_maps_to_its_exit() {
        let errors = [
            Error::Config(ConfigError::Unset {
                variable: "CONFIG",
                hint: "set it",
            }),
            Error::NothingToEnroll,
            Error::NoRuntimeDirectory,
            Error::Signals(io::ErrorKind::Other.into()),
            Error::Header(LuksError::Slot {
                device: "/dev/vda2".to_owned(),
                slot: "x".to_owned(),
            }),
        ];

        assert_eq!(
            errors.map(|error| (error.code(), error.exit().code())),
            [
                ("SETTINGS_PATH_NOT_FOUND", 1),
                ("ENROLL_HOST_UNAVAILABLE", 1),
                ("ENROLL_RUNTIME_DIRECTORY_NOT_FOUND", 1),
                ("ENROLL_SIGNALS_PROVIDER_FAILURE", 1),
                ("ENROLL_HEADER_PROVIDER_FAILURE", 1),
            ]
        );
    }
}
