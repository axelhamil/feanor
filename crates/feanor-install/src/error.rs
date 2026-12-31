use std::io;
use std::path::PathBuf;

use feanor_kit::interrupt::Interrupted;
use feanor_kit::os::partitions::PartitionsError;
use feanor_kit::{Coded, ConfigError, Exit, InteractError, ProviderFailure, RunError};

use crate::domain::args::ParseError;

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
    #[error("{user} is not a user of {host} ({users}).")]
    UnknownUser {
        user: String,
        host: String,
        users: String,
    },
    #[error(
        "{host} does not import the dual-boot feature, so Windows would be missing from its boot menu. Add feanor.features.dual-boot to its imports, rebuild the installer, then run again."
    )]
    WithoutDualBoot { host: String },
    #[error("--yes needs {0}.")]
    UnansweredByYes(String),
    #[error("no disk to install on: plug one in and run feanor install again.")]
    NoDisk,
    #[error("{0} is not a block device.")]
    NotABlockDevice(String),
    #[error("{0} is not a whole writable disk, or it holds this installer.")]
    NotACandidate(String),
    #[error(
        "{} already carries this layout's partition labels, so the install could format it instead of {disk}. Unplug that disk or erase its partitions (wipefs -a), then run feanor install again.",
        holders.join(" ")
    )]
    LayoutElsewhere { holders: Vec<String>, disk: String },
    #[error("cannot list the partition labels: {0}")]
    Partitions(#[from] PartitionsError),
    #[error("the name did not match, nothing was changed.")]
    Unconfirmed,
    #[error("cannot read {}.", path.display())]
    SecretUnreadable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is empty: it must hold {holding}.", path.display())]
    SecretEmpty { path: PathBuf, holding: String },
    #[error("{0}")]
    Terminal(#[source] io::Error),
    #[error("the input ended before an answer")]
    InputEnded,
    #[error(transparent)]
    System(#[from] ProviderFailure),
    #[error("{0}")]
    StepNotRun(#[source] RunError),
    #[error("a step exited with code {0}")]
    ChildFailed(u8),
    #[error(transparent)]
    Interrupted(#[from] Interrupted),
}

impl From<InteractError> for Error {
    fn from(error: InteractError) -> Self {
        match error {
            InteractError::Interrupted(interrupted) => Self::Interrupted(interrupted),
            InteractError::Closed => Self::InputEnded,
            InteractError::Io(error) => Self::Terminal(error),
        }
    }
}

impl Error {
    pub(crate) fn is_silent(&self) -> bool {
        matches!(
            self,
            Self::InputEnded | Self::ChildFailed(_) | Self::Interrupted(_)
        )
    }
}

impl Coded for ParseError {
    fn code(&self) -> &'static str {
        match self {
            Self::Unknown(_) => "INSTALL_ARGS_USAGE",
            Self::Missing(_) => "INSTALL_ARGS_INVALID",
        }
    }
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Sudo(_) => "INSTALL_SUDO_PROVIDER_FAILURE",
            Self::Config(error) => error.code(),
            Self::Arguments(error) => error.code(),
            Self::Signals(_) => "INSTALL_SIGNALS_PROVIDER_FAILURE",
            Self::UnknownUser { .. } => "INSTALL_USER_NOT_FOUND",
            Self::WithoutDualBoot { .. } => "INSTALL_DUAL_BOOT_REFUSED",
            Self::UnansweredByYes(_) => "INSTALL_ANSWER_INVALID",
            Self::NoDisk => "INSTALL_DISK_NOT_FOUND",
            Self::NotABlockDevice(_) => "INSTALL_DISK_INVALID",
            Self::NotACandidate(_) => "INSTALL_DISK_REFUSED",
            Self::LayoutElsewhere { .. } => "INSTALL_LAYOUT_REFUSED",
            Self::Partitions(_) => "INSTALL_PARTITIONS_PROVIDER_FAILURE",
            Self::Unconfirmed => "INSTALL_CONFIRMATION_REFUSED",
            Self::SecretUnreadable { .. } => "INSTALL_SECRET_UNAVAILABLE",
            Self::SecretEmpty { .. } => "INSTALL_SECRET_INVALID",
            Self::Terminal(_) => "INSTALL_TERMINAL_PROVIDER_FAILURE",
            Self::InputEnded => "INSTALL_INPUT_UNAVAILABLE",
            Self::System(failure) => failure.code(),
            Self::StepNotRun(_) => "INSTALL_STEP_PROVIDER_FAILURE",
            Self::ChildFailed(_) => "INSTALL_STEP_CHILD_FAILED",
            Self::Interrupted(interrupted) => interrupted.code(),
        }
    }

    fn exit(&self) -> Exit {
        match self {
            Self::ChildFailed(code) => Exit::Child(*code),
            Self::Interrupted(interrupted) => interrupted.exit(),
            _ => Exit::of_code(self.code()),
        }
    }
}

#[cfg(test)]
mod tests {
    use feanor_kit::interrupt::{SIGINT, SIGTERM};

    use super::*;

    fn failure() -> io::Error {
        io::ErrorKind::Other.into()
    }

    fn assert_table(table: Vec<(Error, &str, u8)>) {
        for (error, code, exit) in table {
            assert_eq!((error.code(), error.exit().code()), (code, exit));
        }
    }

    #[test]
    fn every_code_of_a_refusal_maps_to_its_exit() {
        let disk = || "/dev/vda".to_owned();
        assert_table(vec![
            (
                ConfigError::Unset {
                    variable: "CONFIG",
                    hint: "set it",
                }
                .into(),
                "SETTINGS_PATH_NOT_FOUND",
                1,
            ),
            (
                ParseError::Unknown("--force".to_owned()).into(),
                "INSTALL_ARGS_USAGE",
                2,
            ),
            (
                ParseError::Missing("--disk needs a device").into(),
                "INSTALL_ARGS_INVALID",
                1,
            ),
            (
                Error::UnknownUser {
                    user: "carol".to_owned(),
                    host: "example".to_owned(),
                    users: "alice".to_owned(),
                },
                "INSTALL_USER_NOT_FOUND",
                1,
            ),
            (
                Error::WithoutDualBoot {
                    host: "example".to_owned(),
                },
                "INSTALL_DUAL_BOOT_REFUSED",
                1,
            ),
            (
                Error::UnansweredByYes("--disk".to_owned()),
                "INSTALL_ANSWER_INVALID",
                1,
            ),
            (Error::NoDisk, "INSTALL_DISK_NOT_FOUND", 1),
            (Error::NotABlockDevice(disk()), "INSTALL_DISK_INVALID", 1),
            (Error::NotACandidate(disk()), "INSTALL_DISK_REFUSED", 1),
            (
                Error::LayoutElsewhere {
                    holders: vec!["/dev/vdb1".to_owned()],
                    disk: disk(),
                },
                "INSTALL_LAYOUT_REFUSED",
                1,
            ),
            (Error::Unconfirmed, "INSTALL_CONFIRMATION_REFUSED", 1),
            (
                Error::SecretUnreadable {
                    path: PathBuf::from("/tmp/pass"),
                    source: failure(),
                },
                "INSTALL_SECRET_UNAVAILABLE",
                1,
            ),
            (
                Error::SecretEmpty {
                    path: PathBuf::from("/tmp/pass"),
                    holding: "the disk passphrase".to_owned(),
                },
                "INSTALL_SECRET_INVALID",
                1,
            ),
        ]);
    }

    #[test]
    fn every_code_of_a_failure_maps_to_its_exit() {
        assert_table(vec![
            (Error::Sudo(failure()), "INSTALL_SUDO_PROVIDER_FAILURE", 1),
            (
                Error::Signals(failure()),
                "INSTALL_SIGNALS_PROVIDER_FAILURE",
                1,
            ),
            (
                PartitionsError::Refused("not found".to_owned()).into(),
                "INSTALL_PARTITIONS_PROVIDER_FAILURE",
                1,
            ),
            (
                Error::Terminal(failure()),
                "INSTALL_TERMINAL_PROVIDER_FAILURE",
                1,
            ),
            (Error::InputEnded, "INSTALL_INPUT_UNAVAILABLE", 1),
            (
                ProviderFailure {
                    action: "write",
                    path: PathBuf::from("/tmp/secret.key"),
                    source: failure(),
                }
                .into(),
                "SYSTEM_PROVIDER_FAILURE",
                1,
            ),
            (
                Error::StepNotRun(RunError::TimedOut),
                "INSTALL_STEP_PROVIDER_FAILURE",
                1,
            ),
            (Error::ChildFailed(4), "INSTALL_STEP_CHILD_FAILED", 4),
            (Interrupted(SIGINT).into(), "SIGNAL_INTERRUPTED", 130),
            (Interrupted(SIGTERM).into(), "SIGNAL_INTERRUPTED", 143),
        ]);
    }

    #[test]
    fn an_interrupt_exits_130_and_a_stop_request_143() {
        assert_eq!(Error::from(Interrupted(2)).exit().code(), 130);
        assert_eq!(Error::from(Interrupted(15)).exit().code(), 143);
        assert_eq!(Error::from(Interrupted(1)).exit().code(), 129);
    }
}
