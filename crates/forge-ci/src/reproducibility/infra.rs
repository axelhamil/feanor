#![expect(clippy::disallowed_methods)]

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{Error, io_error};

pub(super) const OUT_PATHS: &str = "out-paths";

pub(super) struct Work(TempDir);

impl Work {
    pub(super) fn new() -> Result<Self, Error> {
        tempfile::tempdir()
            .map(Self)
            .map_err(io_error("create a temporary directory"))
    }

    pub(super) fn file(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    pub(super) fn out_path(&self) -> Result<String, Error> {
        let path = fs::read_to_string(self.file(OUT_PATHS))
            .map_err(io_error("read the output path of nix build"))?;
        Ok(path.trim_end_matches('\n').to_owned())
    }
}

pub(super) fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn lines_of(file: &Path) -> Vec<String> {
    let text = fs::read(file)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    text.lines().map(|line| format!("{line}\n")).collect()
}

pub(super) fn tail(log: &Path, lines: usize) -> String {
    let all = lines_of(log);
    all.get(all.len().saturating_sub(lines)..)
        .unwrap_or_default()
        .concat()
}

pub(super) fn head(file: &Path, lines: usize) -> String {
    let all = lines_of(file);
    all.get(..all.len().min(lines)).unwrap_or_default().concat()
}

pub(super) fn remove(path: &Path) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    let _ = if metadata.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
}
