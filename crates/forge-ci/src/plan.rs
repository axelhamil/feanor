#![expect(clippy::disallowed_methods)]

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use forge_kit::{Coded, Commands, Exit, Machine, ProviderFailure};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::jobs::{self, Evaluated, JobsError};
use crate::model::{Event, PlannedJob, SkipReason, SkippedJob};

const USAGE: &str = "usage: ci-plan <event>";
const KERNEL_TIMEOUT: u32 = 240;
const TIMEOUT: u32 = 60;

type Kernels = BTreeMap<String, Vec<String>>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("ci-plan: {0}")]
    Jobs(#[from] JobsError),
    #[error("ci-plan: {0}")]
    Summary(#[source] ProviderFailure),
    #[error("ci-plan: cannot print the plan: {0}")]
    Print(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Usage => "CI_PLAN_USAGE",
            Self::Jobs(error) => error.code(),
            Self::Summary(_) => "CI_PLAN_SUMMARY_PROVIDER_FAILURE",
            Self::Print(_) => "CI_PLAN_OUTPUT_PROVIDER_FAILURE",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct MatrixJob {
    check: String,
    system: String,
    #[serde(default)]
    runner: String,
    #[serde(default)]
    vm: bool,
    #[serde(default, rename = "baseInput")]
    base_input: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(transparent)]
struct ClosureJob(Map<String, Value>);

impl ClosureJob {
    fn runs_on(&self, system: &str) -> bool {
        self.0.get("system").and_then(Value::as_str) == Some(system)
    }

    fn building(mut self, build: bool) -> Self {
        self.0.insert("build".to_owned(), Value::Bool(build));
        self
    }
}

struct Job {
    planned: PlannedJob,
    cached: bool,
    kernel: bool,
}

impl Job {
    fn new(job: &MatrixJob, evaluated: &Evaluated, kernels: &Kernels) -> Self {
        let kernel = compiles_a_kernel(evaluated, kernels);
        Self {
            planned: PlannedJob {
                check: job.check.clone(),
                system: job.system.clone(),
                runner: job.runner.clone(),
                vm: job.vm,
                base_input: job.base_input.clone(),
                timeout: if kernel { KERNEL_TIMEOUT } else { TIMEOUT },
            },
            cached: evaluated.is_cached && job.base_input.is_none(),
            kernel,
        }
    }

    fn skip_reason(&self, event: Event) -> Option<SkipReason> {
        if self.cached {
            return Some(SkipReason::Cached);
        }
        (self.kernel && !event.compiles_kernels()).then_some(SkipReason::CompilesAKernel)
    }

    fn skipped(&self, reason: SkipReason) -> SkippedJob {
        SkippedJob {
            check: self.planned.check.clone(),
            system: self.planned.system.clone(),
            vm: self.planned.vm,
            reason,
        }
    }
}

#[derive(Default)]
struct Plan {
    checks: Vec<PlannedJob>,
    skipped: Vec<SkippedJob>,
    closures: Vec<ClosureJob>,
}

pub fn run(args: &[OsString], machine: &Machine, out: &mut dyn Write) -> Result<Exit, Error> {
    let event = args
        .first()
        .and_then(|event| event.to_str())
        .map(Event::named)
        .ok_or(Error::Usage)?;
    let summary = env::var_os("GITHUB_STEP_SUMMARY")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);

    print_plan(machine, event, summary.as_deref(), out)?;
    Ok(Exit::Success)
}

fn print_plan(
    commands: &dyn Commands,
    event: Event,
    summary: Option<&Path>,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let kernels: Kernels = jobs::ci(commands, "kernels")?;
    let matrix: Vec<MatrixJob> = jobs::ci(commands, "matrix")?;
    let closures: Vec<ClosureJob> = jobs::ci(commands, "closureMatrix")?;
    let perf: Value = jobs::ci(commands, "perfMatrix")?;
    let host_checks: Value = jobs::ci(commands, "hostChecks")?;
    let descriptions: Value = jobs::ci(commands, "descriptions")?;

    let evaluated = jobs::evaluate(commands, true, jobs::workers())?;
    let plan = plan(event, &matrix, closures, &kernels, &evaluated)?;

    if let Some(path) = summary {
        append(path, &summary_of(&plan)).map_err(|source| {
            Error::Summary(ProviderFailure {
                action: "write the summary to",
                path: path.to_path_buf(),
                source,
            })
        })?;
    }

    let lines = [
        ("checks", json(&plan.checks)),
        ("skipped", json(&plan.skipped)),
        ("closures", json(&plan.closures)),
        ("perf", json(&perf)),
        ("hostChecks", json(&host_checks)),
        ("descriptions", json(&descriptions)),
    ];
    let mut text = String::new();
    for (key, value) in lines {
        let _ = writeln!(text, "{key}={value}");
    }
    out.write_all(text.as_bytes()).map_err(Error::Print)
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".to_owned())
}

fn append(path: &Path, text: &str) -> io::Result<()> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(text.as_bytes())
}

fn compiles_a_kernel(evaluated: &Evaluated, kernels: &Kernels) -> bool {
    kernels.get(evaluated.attr.system()).is_some_and(|kernels| {
        evaluated
            .needed_builds
            .iter()
            .any(|needed| kernels.contains(needed))
    })
}

fn plan(
    event: Event,
    matrix: &[MatrixJob],
    closures: Vec<ClosureJob>,
    kernels: &Kernels,
    evaluated: &[Evaluated],
) -> Result<Plan, JobsError> {
    let jobs = matrix
        .iter()
        .map(|job| {
            let found = jobs::find(evaluated, &job.system, &job.check)?;
            Ok(Job::new(job, found, kernels))
        })
        .collect::<Result<Vec<_>, JobsError>>()?;

    let mut plan = Plan {
        closures: closures
            .into_iter()
            .map(|closure| {
                let waits_for_a_kernel = jobs
                    .iter()
                    .any(|job| closure.runs_on(&job.planned.system) && job.kernel && !job.cached);
                closure.building(!waits_for_a_kernel)
            })
            .collect(),
        ..Plan::default()
    };
    for job in jobs {
        match job.skip_reason(event) {
            Some(reason) => plan.skipped.push(job.skipped(reason)),
            None => plan.checks.push(job.planned),
        }
    }
    Ok(plan)
}

fn summary_of(plan: &Plan) -> String {
    let mut summary = format!("### Plan\n\n{} checks to build.\n", plan.checks.len());
    for job in &plan.skipped {
        let _ = writeln!(
            summary,
            "- `{}` ({}): {}",
            job.check, job.system, job.reason
        );
    }
    summary
}
