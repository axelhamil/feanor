use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use forge_kit::{Coded, Commands, Exit, Machine, ProviderFailure, Storage};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::measure::{Measure, RunResult};
use super::plan::{FlakyJob, tree};
use crate::badges_branch::{FlakyHistoryError, flaky_history};
use crate::model::{CheckKey, FlakyHistory, FlakyRecord};
use crate::results::{self, ResultsError};

const USAGE: &str =
    "usage: MATRIX=<all> PLANNED=<checks> ci-flaky-report <results-dir> <history-out-dir>";

const INTRO: &str = "Each VM check is realised once, then rebuilt with `nix build --rebuild` for every run. A run that fails is a test that does not always pass on the same code. A check whose derivation already passed all of its runs is not rerun.";

const TABLE_HEAD: [&str; 6] = [
    "## Flaky VM checks",
    "",
    INTRO,
    "",
    "| Check | System | Pass rate | Median time |",
    "|---|---|---|---|",
];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Named {
    check: String,
    system: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("ci-flaky-report: {variable} is not a JSON list of checks: {source}")]
    Variable {
        variable: &'static str,
        #[source]
        source: serde_json::Error,
    },
    #[error("ci-flaky-report: {} is not valid JSON: {source}", path.display())]
    Result {
        path: PathBuf,
        #[source]
        source: ResultsError,
    },
    #[error(transparent)]
    History(#[from] FlakyHistoryError),
    #[error("ci-flaky-report: {0}")]
    Write(#[from] ProviderFailure),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Usage => "CI_FLAKY_REPORT_USAGE",
            Self::Variable { .. } => "CI_FLAKY_REPORT_ENVIRONMENT_INVALID",
            Self::Result { .. } => "CI_FLAKY_REPORT_RESULT_INVALID",
            Self::History(error) => error.code(),
            Self::Write(_) => "CI_FLAKY_REPORT_HISTORY_PROVIDER_FAILURE",
        }
    }
}

struct Measured<'a> {
    record: &'a FlakyRecord,
    measure: Measure,
}

impl<'a> Measured<'a> {
    fn of(record: &'a FlakyRecord, rerun: bool) -> Self {
        Self {
            record,
            measure: Measure::of(record, rerun),
        }
    }
}

struct Row<'a> {
    job: &'a FlakyJob,
    measured: Option<Measured<'a>>,
}

impl Row<'_> {
    fn cells(&self) -> String {
        let FlakyJob { check, system, .. } = self.job;
        let result = match self.measured.as_ref().map(|measured| &measured.measure) {
            None => "no result | |".to_owned(),
            Some(measure) => {
                let note = if measure.rerun {
                    ""
                } else {
                    " (not rerun, unchanged)"
                };
                format!("{} %{note} | {} s |", measure.rate(), measure.median)
            }
        };
        format!("| `{check}` | {system} | {result}")
    }

    fn flaky(&self) -> Option<String> {
        let measure = &self.measured.as_ref()?.measure;
        if measure.always_passed() {
            return None;
        }

        let runs = if measure.total == 1 { "run" } else { "runs" };
        Some(format!(
            "`{}` passed {} of its {} {runs}.",
            self.job.check, measure.passed, measure.total
        ))
    }

    fn missing(&self) -> Option<String> {
        self.measured.is_none().then(|| {
            format!(
                "`{}` wrote no result: its job failed or hit its time limit, see its log.",
                self.job.check
            )
        })
    }
}

struct Report {
    ok: bool,
    history: FlakyHistory,
    markdown: Vec<String>,
}

impl Report {
    fn of(rows: &[Row], tree: &str) -> Self {
        let flaky: Vec<String> = rows.iter().filter_map(Row::flaky).collect();
        let missing: Vec<String> = rows.iter().filter_map(Row::missing).collect();
        let ok = flaky.is_empty() && missing.is_empty();

        let mut markdown: Vec<String> = TABLE_HEAD.map(str::to_owned).to_vec();
        markdown.extend(rows.iter().map(Row::cells));
        markdown.push(String::new());
        if ok {
            markdown.push("Every VM check passed all of its runs.".to_owned());
        }
        markdown.extend(flaky);
        markdown.extend(missing);

        Self {
            ok,
            history: FlakyHistory {
                tree: ok.then(|| tree.to_owned()),
                checks: measured_derivations(rows),
            },
            markdown,
        }
    }
}

fn measured_derivations(rows: &[Row]) -> BTreeMap<String, FlakyRecord> {
    rows.iter()
        .filter_map(|row| {
            let measured = row.measured.as_ref()?;
            Some((row.job.drv_path.clone()?, measured.record.clone()))
        })
        .collect()
}

fn rows<'a>(
    matrix: &'a [FlakyJob],
    planned: &[Named],
    results: &'a [RunResult],
    old: &'a FlakyHistory,
) -> Vec<Row<'a>> {
    let results: HashMap<&CheckKey, &FlakyRecord> = results
        .iter()
        .map(|result| (&result.key, &result.record))
        .collect();
    let planned: HashSet<CheckKey> = planned
        .iter()
        .map(|job| CheckKey::new(&job.system, &job.check))
        .collect();

    let mut rows: Vec<Row> = matrix
        .iter()
        .map(|job| {
            let key = CheckKey::new(&job.system, &job.check);
            let recorded = job.drv_path.as_ref().and_then(|drv| old.checks.get(drv));
            let measured = match (results.get(&key), recorded) {
                (Some(new), _) if !new.runs.is_empty() => Some(Measured::of(new, true)),
                (_, Some(recorded)) if !planned.contains(&key) => {
                    Some(Measured::of(recorded, false))
                }
                _ => None,
            };
            Row { job, measured }
        })
        .collect();
    rows.sort_by(|a, b| (&a.job.check, &a.job.system).cmp(&(&b.job.check, &b.job.system)));
    rows
}

fn variable<T: DeserializeOwned>(variable: &'static str, text: &str) -> Result<T, Error> {
    serde_json::from_str(text).map_err(|source| Error::Variable { variable, source })
}

fn load_results(dir: &Path) -> Result<Vec<RunResult>, Error> {
    let loaded = results::load(dir);
    if let Some(unreadable) = loaded.unreadable.into_iter().next() {
        return Err(Error::Result {
            path: unreadable.path,
            source: unreadable.error,
        });
    }
    Ok(loaded.values)
}

fn write_history(
    storage: &dyn Storage,
    dir: &Path,
    history: &FlakyHistory,
) -> Result<(), ProviderFailure> {
    let path = dir.join("flaky.json");
    let failed = |source| ProviderFailure {
        action: "write",
        path: path.clone(),
        source,
    };
    storage.create_dirs(dir).map_err(failed)?;
    let text = serde_json::to_string_pretty(history).map_err(|error| failed(error.into()))?;
    storage
        .write(&path, (text + "\n").as_bytes())
        .map_err(failed)
}

#[derive(Debug, Default)]
pub struct Environment {
    pub matrix: Option<String>,
    pub planned: Option<String>,
}

struct Request<'a> {
    matrix: &'a str,
    planned: &'a str,
    results_dir: &'a Path,
    history_dir: &'a Path,
}

impl<'a> Request<'a> {
    fn of(args: &'a [OsString], environment: &'a Environment) -> Option<Self> {
        let [results_dir, history_dir] = args else {
            return None;
        };
        Some(Self {
            matrix: environment.matrix.as_deref()?,
            planned: environment.planned.as_deref().unwrap_or("[]"),
            results_dir: Path::new(results_dir),
            history_dir: Path::new(history_dir),
        })
    }
}

fn write_report(
    commands: &dyn Commands,
    storage: &dyn Storage,
    request: &Request,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<bool, Error> {
    let matrix: Vec<FlakyJob> = variable("MATRIX", request.matrix)?;
    let planned: Vec<Named> = variable("PLANNED", request.planned)?;
    let results = load_results(request.results_dir)?;
    let old = flaky_history(commands, ".", err)?;
    let tree = tree(commands).unwrap_or_default();

    let report = Report::of(&rows(&matrix, &planned, &results, &old), &tree);
    write_history(storage, request.history_dir, &report.history)?;
    for line in &report.markdown {
        let _ = writeln!(out, "{line}");
    }
    Ok(report.ok)
}

pub fn run(
    args: &[OsString],
    environment: &Environment,
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    if args
        .first()
        .is_some_and(|arg| arg == "-h" || arg == "--help")
    {
        let _ = writeln!(out, "{USAGE}");
        return Ok(Exit::Success);
    }

    let request = Request::of(args, environment).ok_or(Error::Usage)?;
    if write_report(machine, machine, &request, out, err)? {
        return Ok(Exit::Success);
    }
    Ok(Exit::Failure)
}
