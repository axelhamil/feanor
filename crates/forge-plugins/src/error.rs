use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::time::Duration;

use forge_contracts::plugin::CONTRACT;
use forge_kit::{Coded, process};

use crate::app::describe::DESCRIBE_FLAG;

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error(
        "unknown command `{0}`: it is no built-in, and no forge-{0} is in FORGE_COMMANDS_PATH or PATH"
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
        "{path} follows forge contract {found}, and this forge follows contract {CONTRACT}: update the command or forge"
    )]
    Contract { path: PathBuf, found: u64 },
}

impl Coded for PluginError {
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
