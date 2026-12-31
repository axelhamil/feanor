use std::path::PathBuf;

use feanor_kit::{Coded, ProviderFailure, RunError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "try-install: {0} looks like a device: try-install never touches a real disk, it installs on a disk image. To install on a machine, boot the ISO on it (docs/tutorials/install.md)."
    )]
    Device(String),
    #[error(
        "try-install: no installer for {host}, hosts with one: {known} (a host gets one when it lists \"disk\" in features)"
    )]
    Host { host: String, known: String },
    #[error(
        "try-install: {} is missing or not writable: enable virtualisation in the firmware and join the kvm group, since an install without KVM takes hours",
        .0.display()
    )]
    Kvm(PathBuf),
    #[error("try-install: neither XDG_STATE_HOME nor HOME says where to keep the disk image")]
    NoHome,
    #[error("try-install: no ISO in {}", .0.display())]
    NoIso(PathBuf),
    #[error("try-install: swtpm did not open its socket within 10 seconds")]
    NoSocket,
    #[error("try-install: {0}")]
    Files(#[source] ProviderFailure),
    #[error("try-install: {0}")]
    Run(#[source] RunError),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Device(_) => "CI_TRY_INSTALL_DEVICE_REFUSED",
            Self::Host { .. } => "CI_TRY_INSTALL_HOST_NOT_FOUND",
            Self::Kvm(_) => "CI_TRY_INSTALL_KVM_UNAVAILABLE",
            Self::NoHome => "CI_TRY_INSTALL_STATE_CONFIG_INVALID",
            Self::NoIso(_) => "CI_TRY_INSTALL_ISO_NOT_FOUND",
            Self::NoSocket => "CI_TRY_INSTALL_TPM_UNAVAILABLE",
            Self::Files(_) => "CI_TRY_INSTALL_FILES_PROVIDER_FAILURE",
            Self::Run(_) => "CI_TRY_INSTALL_COMMAND_PROVIDER_FAILURE",
        }
    }
}
