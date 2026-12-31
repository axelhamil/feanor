#![expect(clippy::disallowed_methods)]

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::machine::find_in_path;

#[must_use]
pub fn runs_as_root() -> bool {
    rustix::process::geteuid().is_root()
}

#[must_use]
pub fn exec_as_root(program: &Path, args: &[OsString]) -> io::Error {
    Command::new("sudo").arg(program).args(args).exec()
}

#[must_use]
pub fn resolve(argv0: &OsStr, search_path: &OsStr) -> PathBuf {
    let program = PathBuf::from(argv0);
    if program.components().count() > 1 {
        return program;
    }
    find_in_path(&program, search_path).unwrap_or(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_name_is_looked_up_and_a_path_or_an_unknown_name_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let feanor = dir.path().join("feanor");
        std::os::unix::fs::symlink("/proc/self/exe", &feanor).unwrap();
        let resolved = |argv0: &str| resolve(argv0.as_ref(), dir.path().as_os_str());

        assert_eq!(resolved("feanor"), feanor);
        assert_eq!(resolved("./feanor"), Path::new("./feanor"));
        assert_eq!(resolved("nowhere"), Path::new("nowhere"));
    }
}
