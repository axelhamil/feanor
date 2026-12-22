mod causes;
mod inputs;
mod markdown;
mod metrics;
mod sections;
mod truncate;
mod view;

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;

use forge_kit::{Coded, Exit};
use serde_json::Value;

use crate::model::{Status, json_or_none};
use crate::results;
use causes::Causes;
pub use causes::CausesError;
use inputs::{Inputs, boots_of, readable};
use view::View;

const USAGE: &str = "usage: ci-report [--comment]";

const SUMMARY_LIMIT: usize = 1_048_576;
const COMMENT_LIMIT: usize = 65_536;
const SUMMARY_FOOTER: &str =
    "The report is too long for the run summary: the end is cut, the build logs hold every detail.";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("ci-report: {0}")]
    Causes(#[from] CausesError),
    #[error("ci-report: cannot write the report: {0}")]
    Print(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Usage => "CI_REPORT_USAGE",
            Self::Causes(error) => error.code(),
            Self::Print(_) => "CI_REPORT_OUTPUT_PROVIDER_FAILURE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Summary,
    Comment,
}

impl Mode {
    fn parse(args: &[OsString]) -> Option<Self> {
        match args.first().map(|arg| arg.to_str()) {
            None | Some(Some("")) => Some(Self::Summary),
            Some(Some("--comment")) => Some(Self::Comment),
            Some(_) => None,
        }
    }

    fn limit(self) -> usize {
        match self {
            Self::Summary => SUMMARY_LIMIT,
            Self::Comment => COMMENT_LIMIT,
        }
    }

    fn footer(self, run: &str) -> String {
        match self {
            Self::Summary => SUMMARY_FOOTER.to_owned(),
            Self::Comment => format!(
                "The report is too long for a comment: read it in full in the [run summary]({run})."
            ),
        }
    }
}

#[derive(Debug, Default)]
pub struct Environment {
    pub results_dir: PathBuf,
    pub planned: Option<String>,
    pub skipped: Option<String>,
    pub host_checks: Option<String>,
    pub descriptions: Option<String>,
    pub cache_outcome: String,
    pub lint_result: String,
    pub plan_result: String,
    pub run_url: Option<String>,
}

fn lint(result: &str) -> Status {
    match result {
        "success" => Status::Passed,
        "failure" => Status::Failed,
        "skipped" => Status::Skipped,
        _ => Status::DidNotFinish,
    }
}

impl Inputs {
    fn of(environment: &Environment) -> Self {
        let dir = environment.results_dir.as_path();
        let base_boot = results::text(&dir.join("base/boot-time.json"));
        Self {
            planned: json_or_none::<Vec<Value>>(environment.planned.as_deref()).map(readable),
            skipped: json_or_none(environment.skipped.as_deref())
                .map(readable)
                .unwrap_or_default(),
            hosts: json_or_none(environment.host_checks.as_deref()).unwrap_or_default(),
            descriptions: json_or_none(environment.descriptions.as_deref()).unwrap_or_default(),
            base_boot: json_or_none(base_boot.as_deref())
                .as_ref()
                .map(boots_of)
                .unwrap_or_default(),
            results: results::load(dir).values,
            perf: results::perf(dir),
            cache_unreachable: environment.cache_outcome == "failure",
            lint: lint(&environment.lint_result),
            plan_failed: environment.plan_result == "failure",
            run: environment.run_url.clone(),
        }
    }
}

pub fn run(
    args: &[OsString],
    environment: &Environment,
    out: &mut dyn Write,
) -> Result<Exit, Error> {
    let mode = Mode::parse(args).ok_or(Error::Usage)?;
    let causes = Causes::embedded()?;
    let dir = environment.results_dir.as_path();
    let inputs = Inputs::of(environment);

    let mut report = String::new();
    sections::render(&View::build(&inputs, &causes), &mut report);
    sections::changes::render(
        &results::markdown(dir, "drv-"),
        &results::markdown(dir, "closure-"),
        &mut report,
    );

    let footer = mode.footer(inputs.run.as_deref().unwrap_or_default());
    let report = truncate::truncate(&report, mode.limit(), &footer);
    out.write_all(report.as_bytes()).map_err(Error::Print)?;
    Ok(Exit::Success)
}
