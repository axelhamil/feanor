#![expect(clippy::disallowed_methods)]

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::publish::{PublishError, io_error};
use crate::results::json_files;

pub(super) fn work_dir() -> Result<TempDir, PublishError> {
    tempfile::tempdir().map_err(io_error("create a temporary directory"))
}

pub(super) struct Badges {
    files: Vec<PathBuf>,
}

impl Badges {
    pub(super) fn of(dir: &Path) -> Result<Self, PublishError> {
        if !dir.is_dir() {
            return Err(PublishError::NoDir(dir.to_path_buf()));
        }

        let dir = fs::canonicalize(dir).map_err(io_error("resolve the badges dir"))?;
        let files = json_files(&dir);
        if files.is_empty() {
            return Err(PublishError::NoBadges(dir));
        }
        Ok(Self { files })
    }

    pub(super) fn names(&self) -> Vec<String> {
        self.files
            .iter()
            .filter_map(|badge| Some(badge.file_name()?.to_string_lossy().into_owned()))
            .collect()
    }

    pub(super) fn copy_to(&self, checkout: &Path) -> Result<(), PublishError> {
        for badge in &self.files {
            let Some(name) = badge.file_name() else {
                continue;
            };
            fs::copy(badge, checkout.join(name)).map_err(io_error("copy the badges"))?;
        }
        Ok(())
    }
}
