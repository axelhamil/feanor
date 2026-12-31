use std::path::Path;

use crate::ports::files::Files;

const EFI: &str = "/sys/firmware/efi";
const EFI_GLOBAL: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecureBoot {
    NoUefi,
    SetupMode,
    Enforced,
    Disabled,
}

#[must_use]
pub fn is_uefi(files: &dyn Files) -> bool {
    files.is_dir(Path::new(EFI))
}

#[must_use]
pub fn secure_boot(files: &dyn Files) -> SecureBoot {
    if !is_uefi(files) {
        return SecureBoot::NoUefi;
    }

    if variable(files, "SetupMode") == Some(1) {
        return SecureBoot::SetupMode;
    }
    if variable(files, "SecureBoot") == Some(1) {
        return SecureBoot::Enforced;
    }
    SecureBoot::Disabled
}

fn variable(files: &dyn Files, name: &str) -> Option<u8> {
    let path = format!("{EFI}/efivars/{name}-{EFI_GLOBAL}");
    let bytes = files.read(Path::new(&path)).ok()?;
    bytes.get(4).copied()
}
