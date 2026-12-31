use std::ffi::OsString;
use std::io::{self, Write};

use feanor_kit::{Coded, Commands, Exit, Git, Machine, RunError};
use serde::{Deserialize, Serialize};

use super::RUNS;
use crate::badges_branch::{FlakyHistoryError, flaky_history};
use crate::jobs::{self, JobsError};
use crate::model::FlakyHistory;

const USAGE: &str = "usage: ci-flaky-plan";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlakyJob {
    pub check: String,
    pub system: String,
    pub runner: String,
    #[serde(default, rename = "drvPath", skip_serializing_if = "Option::is_none")]
    pub drv_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub checks: Vec<FlakyJob>,
    pub all: Vec<FlakyJob>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error(transparent)]
    History(#[from] FlakyHistoryError),
    #[error("ci-flaky-plan: git rev-parse HEAD^{{tree}} failed: {0}")]
    Git(#[from] RunError),
    #[error("ci-flaky-plan: git rev-parse HEAD^{{tree}} failed: {0}")]
    NoTree(String),
    #[error("ci-flaky-plan: {0}")]
    Jobs(#[source] JobsError),
    #[error("{0}")]
    DoesNotEvaluate(#[source] JobsError),
    #[error("ci-flaky-plan: cannot print the plan: {0}")]
    Print(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Usage => "CI_FLAKY_PLAN_USAGE",
            Self::History(error) => error.code(),
            Self::Git(_) => "CI_FLAKY_PLAN_TREE_PROVIDER_FAILURE",
            Self::NoTree(_) => "CI_FLAKY_PLAN_TREE_NOT_FOUND",
            Self::Jobs(error) | Self::DoesNotEvaluate(error) => error.code(),
            Self::Print(_) => "CI_FLAKY_PLAN_OUTPUT_PROVIDER_FAILURE",
        }
    }
}

impl From<JobsError> for Error {
    fn from(error: JobsError) -> Self {
        match error {
            JobsError::DoesNotEvaluate(_) => Self::DoesNotEvaluate(error),
            other => Self::Jobs(other),
        }
    }
}

pub(crate) fn tree(commands: &dyn Commands) -> Result<String, Error> {
    let answer = Git::new(commands, ".").quiet(&["rev-parse", "HEAD^{tree}"])?;
    if !answer.succeeded() {
        return Err(Error::NoTree(answer.stderr.trim().to_owned()));
    }
    Ok(answer.line().to_owned())
}

fn measured(history: &FlakyHistory, job: &FlakyJob) -> bool {
    let Some(record) = job
        .drv_path
        .as_ref()
        .and_then(|drv| history.checks.get(drv))
    else {
        return false;
    };
    record.runs.len() >= RUNS as usize && record.runs.iter().all(|run| run.passed)
}

pub fn plan(commands: &dyn Commands, err: &mut dyn Write) -> Result<Plan, Error> {
    let history = flaky_history(commands, ".", err)?;
    let tree = tree(commands)?;
    if history.tree.as_deref() == Some(tree.as_str()) {
        let _ = writeln!(
            err,
            "ci-flaky-plan: this tree was already measured and every VM check passed all of its runs"
        );
        return Ok(Plan::default());
    }

    let all = with_derivations(commands, jobs::ci(commands, "flakyMatrix")?)?;
    let checks = all
        .iter()
        .filter(|job| !measured(&history, job))
        .map(|job| FlakyJob {
            runs: Some(RUNS),
            ..job.clone()
        })
        .collect();
    Ok(Plan { checks, all })
}

fn with_derivations(
    commands: &dyn Commands,
    jobs: Vec<FlakyJob>,
) -> Result<Vec<FlakyJob>, JobsError> {
    let evaluated = jobs::evaluate(commands, false, jobs::workers())?;
    jobs.into_iter()
        .map(|job| {
            let found = jobs::find(&evaluated, &job.system, &job.check)?;
            let drv_path = found
                .drv_path
                .clone()
                .ok_or_else(|| JobsError::Missing(found.attr.clone()))?;
            Ok(FlakyJob {
                drv_path: Some(drv_path),
                runs: None,
                ..job
            })
        })
        .collect()
}

fn compact<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".to_owned())
}

pub fn run(
    args: &[OsString],
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    match args.first() {
        Some(arg) if arg == "-h" || arg == "--help" => {
            let _ = writeln!(out, "{USAGE}");
            return Ok(Exit::Success);
        }
        Some(arg) if !arg.is_empty() => return Err(Error::Usage),
        _ => {}
    }

    let plan = plan(machine, err)?;
    writeln!(out, "checks={}", compact(&plan.checks)).map_err(Error::Print)?;
    writeln!(out, "all={}", compact(&plan.all)).map_err(Error::Print)?;
    Ok(Exit::Success)
}
