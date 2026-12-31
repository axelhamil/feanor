#![expect(clippy::disallowed_methods)]

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

#[must_use]
pub fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

#[must_use]
pub fn find_in_path(program: impl AsRef<Path>, search_path: impl AsRef<OsStr>) -> Option<PathBuf> {
    env::split_paths(search_path.as_ref())
        .map(|dir| dir.join(program.as_ref()))
        .find(|candidate| is_executable(candidate))
}
