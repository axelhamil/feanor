use std::io::Write;

use feanor_kit::{Coded, Commands};

use super::read::{ReadError, read};
use crate::model::{FlakyHistory, json_or_none};

const FLAKY_FILE: &str = "flaky.json";

#[derive(Debug, thiserror::Error)]
pub enum FlakyHistoryError {
    #[error(
        "flaky-history: without the record, every VM check would be measured again; fix the fetch instead"
    )]
    Fetch,
}

impl Coded for FlakyHistoryError {
    fn code(&self) -> &'static str {
        "CI_FLAKY_HISTORY_UNAVAILABLE"
    }
}

pub fn flaky_history(
    commands: &dyn Commands,
    repo: &str,
    err: &mut dyn Write,
) -> Result<FlakyHistory, FlakyHistoryError> {
    let found = read(commands, repo, FLAKY_FILE);
    if let Err(error) = &found {
        let _ = writeln!(err, "ci-badges: {error}");
        if matches!(error, ReadError::Fetch) {
            return Err(FlakyHistoryError::Fetch);
        }
    }

    if let Some(history) = json_or_none(found.ok().as_deref()) {
        return Ok(history);
    }

    let _ = writeln!(
        err,
        "flaky-history: no valid flaky.json on the badges branch, every VM check is measured"
    );
    Ok(FlakyHistory::default())
}
