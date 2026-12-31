use std::io;
use std::path::PathBuf;

use feanor_kit::{Coded, ConfigError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no {}, this machine is not a Fëanor host", config.display())]
    NotAHost { config: PathBuf },
    #[error(transparent)]
    Config(ConfigError),
    #[error("cannot write the history: {0}")]
    History(#[source] io::Error),
    #[error("cannot write the report: {0}")]
    Report(#[source] io::Error),
}

impl From<ConfigError> for Error {
    fn from(error: ConfigError) -> Self {
        match error {
            ConfigError::Read { path, source } if source.kind() == io::ErrorKind::NotFound => {
                Self::NotAHost { config: path }
            }
            error => Self::Config(error),
        }
    }
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::NotAHost { .. } => "DOCTOR_CONFIG_NOT_FOUND",
            Self::Config(error) => error.code(),
            Self::History(_) => "DOCTOR_HISTORY_PROVIDER_FAILURE",
            Self::Report(_) => "DOCTOR_REPORT_PROVIDER_FAILURE",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unread(kind: io::ErrorKind) -> Error {
        ConfigError::Read {
            path: PathBuf::from("/etc/feanor/doctor.json"),
            source: kind.into(),
        }
        .into()
    }

    #[test]
    fn every_code_maps_to_its_exit() {
        let errors = [
            unread(io::ErrorKind::NotFound),
            unread(io::ErrorKind::PermissionDenied),
            Error::History(io::ErrorKind::Other.into()),
            Error::Report(io::ErrorKind::Other.into()),
        ];

        assert_eq!(
            errors.map(|error| (error.code(), error.exit().code())),
            [
                ("DOCTOR_CONFIG_NOT_FOUND", 1),
                ("SETTINGS_READ_PROVIDER_FAILURE", 1),
                ("DOCTOR_HISTORY_PROVIDER_FAILURE", 1),
                ("DOCTOR_REPORT_PROVIDER_FAILURE", 1),
            ]
        );
    }
}
