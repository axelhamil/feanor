use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::time::Duration;

use feanor_contracts::plugin::{CONTRACT, LineError};
use feanor_kit::{Coded, process};

use crate::app::describe::DESCRIBE_FLAG;
use crate::app::doctor_run::DOCTOR_FLAG;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "unknown command `{0}`: it is no built-in, and no feanor-{0} is in FEANOR_COMMANDS_PATH or PATH"
    )]
    Unknown(String),
    #[error(
        "invalid command name `{0}`: a command name has letters, digits, `-` and `_`, and starts with a letter or digit"
    )]
    InvalidName(String),
    #[error("`{path} {DESCRIBE_FLAG}` did not answer within {}s and was stopped", timeout.as_secs_f32())]
    DescribeTimedOut { path: PathBuf, timeout: Duration },
    #[error("cannot run {path}: {source}")]
    Spawn {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(
        "`{path} {DESCRIBE_FLAG}` printed more than {} bytes",
        process::OUTPUT_LIMIT
    )]
    DescribeTooLong { path: PathBuf },
    #[error("`{path} {DESCRIBE_FLAG}` failed ({status})")]
    DescribeFailed { path: PathBuf, status: ExitStatus },
    #[error("`{path} {DESCRIBE_FLAG}` printed no valid description: {source}")]
    InvalidDescription {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error(
        "{path} follows feanor contract {found}, and this feanor follows contract {CONTRACT}: update the command or feanor"
    )]
    Contract { path: PathBuf, found: u64 },
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Unknown(_) => "PLUGIN_NOT_FOUND",
            Self::InvalidName(_) => "PLUGIN_NAME_INVALID",
            Self::DescribeTimedOut { .. } | Self::DescribeFailed { .. } => {
                "PLUGIN_DESCRIBE_UNAVAILABLE"
            }
            Self::Spawn { .. } => "PLUGIN_SPAWN_PROVIDER_FAILURE",
            Self::DescribeTooLong { .. } | Self::InvalidDescription { .. } => {
                "PLUGIN_DESCRIPTION_INVALID"
            }
            Self::Contract { .. } => "PLUGIN_CONTRACT_REFUSED",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ForkProblem {
    #[error("`{name} {DOCTOR_FLAG}` did not answer within {}s and was stopped", timeout.as_secs_f32())]
    TimedOut { name: String, timeout: Duration },
    #[error("cannot run {name}: {source}")]
    Spawn {
        name: String,
        #[source]
        source: io::Error,
    },
    #[error(
        "`{name} {DOCTOR_FLAG}` printed more than {} bytes, its output was cut",
        process::OUTPUT_LIMIT
    )]
    TooLong { name: String },
    #[error("printed an invalid line: {0}")]
    InvalidLine(#[source] LineError),
    #[error("`{name} {DOCTOR_FLAG}` failed ({status})")]
    Failed { name: String, status: ExitStatus },
    #[error("`{name} {DOCTOR_FLAG}` printed no check")]
    NoCheck { name: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_maps_to_its_exit() {
        let path = || PathBuf::from("/bin/feanor-x");
        let errors = [
            Error::Unknown("x".to_owned()),
            Error::InvalidName("-x".to_owned()),
            Error::DescribeTimedOut {
                path: path(),
                timeout: Duration::from_secs(2),
            },
            Error::Spawn {
                path: path(),
                source: io::ErrorKind::Other.into(),
            },
            Error::DescribeTooLong { path: path() },
            Error::DescribeFailed {
                path: path(),
                status: ExitStatus::default(),
            },
            Error::InvalidDescription {
                path: path(),
                source: serde_json::from_str::<u8>("").unwrap_err(),
            },
            Error::Contract {
                path: path(),
                found: 2,
            },
        ];

        assert_eq!(
            errors.map(|error| (error.code(), error.exit().code())),
            [
                ("PLUGIN_NOT_FOUND", 1),
                ("PLUGIN_NAME_INVALID", 1),
                ("PLUGIN_DESCRIBE_UNAVAILABLE", 1),
                ("PLUGIN_SPAWN_PROVIDER_FAILURE", 1),
                ("PLUGIN_DESCRIPTION_INVALID", 1),
                ("PLUGIN_DESCRIBE_UNAVAILABLE", 1),
                ("PLUGIN_DESCRIPTION_INVALID", 1),
                ("PLUGIN_CONTRACT_REFUSED", 1),
            ]
        );
    }
}
