use std::io;

use forge_kit::Coded;

use crate::settings::ConfigError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("cannot write the history: {0}")]
    History(#[source] io::Error),
    #[error("cannot write the report: {0}")]
    Report(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Config(ConfigError::Missing { .. }) => "DOCTOR_CONFIG_NOT_FOUND",
            Self::Config(ConfigError::Read { .. }) => "DOCTOR_CONFIG_PROVIDER_FAILURE",
            Self::Config(ConfigError::Invalid { .. }) => "DOCTOR_CONFIG_INVALID",
            Self::History(_) => "DOCTOR_HISTORY_PROVIDER_FAILURE",
            Self::Report(_) => "DOCTOR_REPORT_PROVIDER_FAILURE",
        }
    }
}
