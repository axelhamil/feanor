use std::io;
use std::path::PathBuf;

use feanor_kit::interrupt::Interrupted;
use feanor_kit::os::partitions::PartitionsError;
use feanor_kit::{Coded, ConfigError, Exit, ProviderFailure, RunError};

use crate::domain::esp::{BOOT_MANAGER, GENERATIONS, MIB};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sync(#[from] SyncError),
    #[error(transparent)]
    BesideWindows(#[from] BesideWindowsError),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Sync(error) => error.code(),
            Self::BesideWindows(error) => error.code(),
        }
    }

    fn exit(&self) -> Exit {
        match self {
            Self::Sync(error) => error.exit(),
            Self::BesideWindows(error) => error.exit(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("cannot list the partitions: {0}")]
    Partitions(#[from] PartitionsError),
    #[error(
        "could not set the firmware boot entries: pick Windows in the menu once its firmware entry exists."
    )]
    BootEntries,
}

impl Coded for SyncError {
    fn code(&self) -> &'static str {
        match self {
            Self::Config(error) => error.code(),
            Self::Partitions(_) => "DUAL_BOOT_PARTITIONS_PROVIDER_FAILURE",
            Self::BootEntries => "DUAL_BOOT_ENTRIES_PROVIDER_FAILURE",
        }
    }

    fn exit(&self) -> Exit {
        Exit::Success
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BesideWindowsError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("cannot watch for interrupts: {0}")]
    Signals(#[source] io::Error),
    #[error("{0} is not a block device.")]
    NotABlockDevice(String),
    #[error("{0} is not a NixOS system.")]
    NotASystem(String),
    #[error("{disk} is a partition of {parent}: name the whole disk that holds Windows.")]
    APartition { disk: String, parent: String },
    #[error("cannot list the partitions of {disk}: {source}")]
    Partitions {
        disk: String,
        #[source]
        source: PartitionsError,
    },
    #[error(
        "{0} has no EFI system partition, so no Windows to install beside. Install on a whole disk instead, or check the disk name."
    )]
    NoEsp(String),
    #[error(
        "{disk} has {} EFI system partitions ({}): keep one, then run again.",
        esps.len(),
        esps.join(" ")
    )]
    SeveralEsps { disk: String, esps: Vec<String> },
    #[error("cannot mount the ESP {esp}.")]
    EspNotMounted {
        esp: String,
        #[source]
        source: io::Error,
    },
    #[error("the ESP {esp} holds no {boot_manager}: Windows is not installed on {disk}.", boot_manager = BOOT_MANAGER)]
    NoWindows { esp: String, disk: String },
    #[error(
        "the ESP {esp} has {} MiB free, and this system needs {} MiB to keep {generations} generations ({} MiB each).
Grow the ESP to 1 GiB first: shrink the Windows partition in Windows Disk Management, then move it and grow the ESP with GParted from a live USB.
Otherwise install NixOS on its own disk, which gets its own ESP.",
        free / MIB,
        needed / MIB,
        generation / MIB,
        generations = GENERATIONS
    )]
    SmallEsp {
        esp: String,
        free: u64,
        needed: u64,
        generation: u64,
    },
    #[error("cannot read the partition number of {0}.")]
    UnnumberedEsp(String),
    #[error(
        "{disk} has {} MiB of free space in one block, and NixOS needs at least {} MiB.
Shrink the Windows partition in Windows Disk Management (Shrink Volume), then run again.",
        free / MIB,
        needed / MIB
    )]
    SmallDisk {
        disk: String,
        free: u64,
        needed: u64,
    },
    #[error(
        "the kernel does not show the new partition labels yet: reboot the installer and run again."
    )]
    LabelsNotShown,
    #[error(
        "{} points to {device}, not a partition of {disk}: remove the old feanor labels on the other disk, then run again.",
        link.display()
    )]
    LabelElsewhere {
        link: PathBuf,
        device: String,
        disk: String,
    },
    #[error("cannot read a number from {command}: {printed}")]
    NotANumber { command: String, printed: String },
    #[error("{command} failed: {source}")]
    CommandNotRun {
        command: String,
        #[source]
        source: RunError,
    },
    #[error("{command} failed: {complaint}")]
    CommandFailed { command: String, complaint: String },
    #[error(transparent)]
    System(#[from] ProviderFailure),
    #[error(transparent)]
    Interrupted(#[from] Interrupted),
}

impl Coded for BesideWindowsError {
    fn code(&self) -> &'static str {
        match self {
            Self::Config(error) => error.code(),
            Self::Signals(_) => "DUAL_BOOT_SIGNALS_PROVIDER_FAILURE",
            Self::NotABlockDevice(_) => "DUAL_BOOT_DISK_INVALID",
            Self::NotASystem(_) => "DUAL_BOOT_SYSTEM_INVALID",
            Self::APartition { .. } => "DUAL_BOOT_PARTITION_REFUSED",
            Self::Partitions { .. } => "DUAL_BOOT_PARTITIONS_PROVIDER_FAILURE",
            Self::NoEsp(_) => "DUAL_BOOT_ESP_NOT_FOUND",
            Self::SeveralEsps { .. } => "DUAL_BOOT_ESP_REFUSED",
            Self::EspNotMounted { .. } => "DUAL_BOOT_ESP_PROVIDER_FAILURE",
            Self::NoWindows { .. } => "DUAL_BOOT_WINDOWS_NOT_FOUND",
            Self::SmallEsp { .. } => "DUAL_BOOT_ESP_SPACE_REFUSED",
            Self::UnnumberedEsp(_) => "DUAL_BOOT_ESP_NUMBER_INVALID",
            Self::SmallDisk { .. } => "DUAL_BOOT_DISK_SPACE_REFUSED",
            Self::LabelsNotShown => "DUAL_BOOT_LABELS_UNAVAILABLE",
            Self::LabelElsewhere { .. } => "DUAL_BOOT_LABEL_REFUSED",
            Self::NotANumber { .. } => "DUAL_BOOT_COMMAND_OUTPUT_INVALID",
            Self::CommandNotRun { .. } | Self::CommandFailed { .. } => {
                "DUAL_BOOT_COMMAND_PROVIDER_FAILURE"
            }
            Self::System(failure) => failure.code(),
            Self::Interrupted(interrupted) => interrupted.code(),
        }
    }

    fn exit(&self) -> Exit {
        match self {
            Self::Interrupted(interrupted) => interrupted.exit(),
            _ => Exit::of_code(self.code()),
        }
    }
}

#[cfg(test)]
mod tests {
    use feanor_kit::interrupt::SIGTERM;

    use super::BesideWindowsError as Beside;
    use super::*;

    fn failure() -> io::Error {
        io::ErrorKind::Other.into()
    }

    fn unset() -> ConfigError {
        ConfigError::Unset {
            variable: "CONFIG",
            hint: "set it",
        }
    }

    fn lsblk() -> PartitionsError {
        PartitionsError::Refused("not found".to_owned())
    }

    fn assert_table<E: Into<Error>>(table: Vec<(E, &str, u8)>) {
        for (error, code, exit) in table {
            let error: Error = error.into();
            assert_eq!((error.code(), error.exit().code()), (code, exit));
        }
    }

    #[test]
    fn every_sync_code_maps_to_success() {
        assert_table(vec![
            (SyncError::from(unset()), "SETTINGS_PATH_NOT_FOUND", 0),
            (
                SyncError::from(lsblk()),
                "DUAL_BOOT_PARTITIONS_PROVIDER_FAILURE",
                0,
            ),
            (
                SyncError::BootEntries,
                "DUAL_BOOT_ENTRIES_PROVIDER_FAILURE",
                0,
            ),
        ]);
    }

    #[test]
    fn every_code_of_a_refused_disk_maps_to_its_exit() {
        let text = || "/dev/vdb".to_owned();
        assert_table(vec![
            (Beside::NotABlockDevice(text()), "DUAL_BOOT_DISK_INVALID", 1),
            (Beside::NotASystem(text()), "DUAL_BOOT_SYSTEM_INVALID", 1),
            (
                Beside::APartition {
                    disk: text(),
                    parent: text(),
                },
                "DUAL_BOOT_PARTITION_REFUSED",
                1,
            ),
            (Beside::NoEsp(text()), "DUAL_BOOT_ESP_NOT_FOUND", 1),
            (
                Beside::SeveralEsps {
                    disk: text(),
                    esps: vec![text()],
                },
                "DUAL_BOOT_ESP_REFUSED",
                1,
            ),
            (
                Beside::NoWindows {
                    esp: text(),
                    disk: text(),
                },
                "DUAL_BOOT_WINDOWS_NOT_FOUND",
                1,
            ),
            (
                Beside::SmallEsp {
                    esp: text(),
                    free: 0,
                    needed: 1,
                    generation: 1,
                },
                "DUAL_BOOT_ESP_SPACE_REFUSED",
                1,
            ),
            (
                Beside::UnnumberedEsp(text()),
                "DUAL_BOOT_ESP_NUMBER_INVALID",
                1,
            ),
            (
                Beside::SmallDisk {
                    disk: text(),
                    free: 0,
                    needed: 1,
                },
                "DUAL_BOOT_DISK_SPACE_REFUSED",
                1,
            ),
            (Beside::LabelsNotShown, "DUAL_BOOT_LABELS_UNAVAILABLE", 1),
            (
                Beside::LabelElsewhere {
                    link: PathBuf::from("/dev/disk"),
                    device: text(),
                    disk: text(),
                },
                "DUAL_BOOT_LABEL_REFUSED",
                1,
            ),
        ]);
    }

    #[test]
    fn every_code_of_a_failure_maps_to_its_exit() {
        let text = || "/dev/vdb".to_owned();
        assert_table(vec![
            (Beside::from(unset()), "SETTINGS_PATH_NOT_FOUND", 1),
            (
                Beside::Signals(failure()),
                "DUAL_BOOT_SIGNALS_PROVIDER_FAILURE",
                1,
            ),
            (
                Beside::Partitions {
                    disk: text(),
                    source: lsblk(),
                },
                "DUAL_BOOT_PARTITIONS_PROVIDER_FAILURE",
                1,
            ),
            (
                Beside::EspNotMounted {
                    esp: text(),
                    source: failure(),
                },
                "DUAL_BOOT_ESP_PROVIDER_FAILURE",
                1,
            ),
            (
                Beside::NotANumber {
                    command: text(),
                    printed: String::new(),
                },
                "DUAL_BOOT_COMMAND_OUTPUT_INVALID",
                1,
            ),
            (
                Beside::CommandNotRun {
                    command: text(),
                    source: RunError::TimedOut,
                },
                "DUAL_BOOT_COMMAND_PROVIDER_FAILURE",
                1,
            ),
            (
                Beside::CommandFailed {
                    command: text(),
                    complaint: String::new(),
                },
                "DUAL_BOOT_COMMAND_PROVIDER_FAILURE",
                1,
            ),
            (
                ProviderFailure {
                    action: "read the size of",
                    path: PathBuf::from("/kernel"),
                    source: failure(),
                }
                .into(),
                "SYSTEM_PROVIDER_FAILURE",
                1,
            ),
            (Interrupted(SIGTERM).into(), "SIGNAL_INTERRUPTED", 143),
        ]);
    }
}
