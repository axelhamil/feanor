#![expect(clippy::disallowed_methods)]

mod causes;
mod inputs;
mod markdown;
mod metrics;
mod sections;
mod truncate;
mod view;

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use forge_kit::{Coded, Exit};
use serde_json::Value;

use crate::model::{Status, env_json, json_or_none};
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

fn text_env(name: &str) -> String {
    env::var(name).unwrap_or_default()
}

fn results_dir() -> PathBuf {
    let dir = text_env("RESULTS_DIR");
    if dir.is_empty() {
        return PathBuf::from("results");
    }

    PathBuf::from(dir)
}

fn markdown_files(dir: &Path, prefix: &str) -> String {
    results::files_with(dir, "md")
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(prefix))
        })
        .filter_map(|file| fs::read(file).ok())
        .fold(String::new(), |mut texts, bytes| {
            texts.push_str(&String::from_utf8_lossy(&bytes));
            texts.push('\n');
            texts
        })
}

fn closures(dir: &Path) -> String {
    markdown_files(dir, "closure-")
}

fn derivations(dir: &Path) -> String {
    markdown_files(dir, "drv-")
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
    fn from_env(dir: &Path) -> Self {
        let base_boot = fs::read_to_string(dir.join("base/boot-time.json")).ok();
        Self {
            planned: env_json::<Vec<Value>>("PLANNED").map(readable),
            skipped: env_json("SKIPPED").map(readable).unwrap_or_default(),
            hosts: env_json("HOST_CHECKS").unwrap_or_default(),
            descriptions: env_json("DESCRIPTIONS").unwrap_or_default(),
            base_boot: json_or_none(base_boot.as_deref())
                .as_ref()
                .map(boots_of)
                .unwrap_or_default(),
            results: results::load(dir).values,
            perf: results::perf(dir),
            cache_unreachable: text_env("CACHE_OUTCOME") == "failure",
            lint: lint(&text_env("LINT_RESULT")),
            plan_failed: text_env("PLAN_RESULT") == "failure",
            run: Some(text_env("RUN_URL")).filter(|run| !run.is_empty()),
        }
    }
}

pub fn run(args: &[OsString], out: &mut dyn Write) -> Result<Exit, Error> {
    let mode = Mode::parse(args).ok_or(Error::Usage)?;
    let causes = Causes::embedded()?;
    let dir = results_dir();
    let inputs = Inputs::from_env(&dir);

    let mut report = String::new();
    sections::render(&View::build(&inputs, &causes), &mut report);
    sections::changes::render(&derivations(&dir), &closures(&dir), &mut report);

    let footer = mode.footer(inputs.run.as_deref().unwrap_or_default());
    let report = truncate::truncate(&report, mode.limit(), &footer);
    out.write_all(report.as_bytes()).map_err(Error::Print)?;
    Ok(Exit::Success)
}
