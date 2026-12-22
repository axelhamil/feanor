#![expect(clippy::disallowed_methods)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::run::{Error, io_error};
use crate::model::FlakyRecord;

pub(super) struct Work(TempDir);

impl Work {
    pub(super) fn new(results: &Path) -> Result<Self, Error> {
        let work = tempfile::tempdir().map_err(io_error("create a temporary directory"))?;
        fs::create_dir_all(results).map_err(io_error("create the results directory"))?;
        Ok(Self(work))
    }

    pub(super) fn log(&self) -> PathBuf {
        self.0.path().join("log")
    }

    pub(super) fn logged(&self) -> String {
        let bytes = fs::read(self.log()).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

pub(super) fn timed<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let done = work();
    (done, start.elapsed())
}

pub(super) fn write_record(path: &Path, record: &FlakyRecord) -> Result<(), Error> {
    let mut text = serde_json::to_string_pretty(record)
        .map_err(|error| io_error("write the result")(error.into()))?;
    text.push('\n');
    fs::write(path, text).map_err(io_error("write the result"))
}
