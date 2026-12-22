#![expect(clippy::disallowed_methods)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use forge_kit::{Coded, Exit, Machine, ProviderFailure};

use crate::badges_branch::{self, PublishError, ReadError};
use crate::model::{
    Badge, BootTime, CheckResult, HostChecks, JobStatus, PlannedJob, SkippedJob, Status, Verdict,
    json_or_none, seconds, statuses,
};
use crate::results;

const USAGE: &str = "usage: ci-badges checks <out-dir>
       ci-badges reproducibility <summary.md> <out-dir>
       ci-badges publish <dir>
       ci-badges read <file>";

const BADGE_COLOR: &str = "5277C3";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("ci-badges: {} does not exist", .0.display())]
    NoSummary(PathBuf),
    #[error("ci-badges: cannot serialize a badge: {0}")]
    Serialize(#[source] serde_json::Error),
    #[error("ci-badges: {0}")]
    Files(#[from] ProviderFailure),
    #[error("ci-badges: {0}")]
    Publish(#[from] PublishError),
    #[error("ci-badges: {0}")]
    Read(#[from] ReadError),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Usage => "CI_BADGES_USAGE",
            Self::NoSummary(_) => "CI_BADGES_SUMMARY_NOT_FOUND",
            Self::Serialize(_) => "CI_BADGES_BADGE_INVALID",
            Self::Files(_) => "CI_BADGES_FILES_PROVIDER_FAILURE",
            Self::Publish(error) => error.code(),
            Self::Read(error) => error.code(),
        }
    }

    fn exit(&self) -> Exit {
        match self {
            Self::Read(error) => error.exit(),
            _ => Exit::of_code(self.code()),
        }
    }
}

fn failed(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Error {
    let path = path.to_path_buf();
    move |source| {
        Error::Files(ProviderFailure {
            action,
            path,
            source,
        })
    }
}

pub fn run(
    args: &[OsString],
    environment: &Environment,
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    let args: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    match args.as_slice() {
        ["checks", out_dir] => checks(environment, Path::new(out_dir), out)?,
        ["reproducibility", summary, out_dir] => {
            reproducibility(Path::new(summary), Path::new(out_dir), out)?;
        }
        ["publish", dir] => {
            let published = badges_branch::publish(machine, ".", Path::new(dir), err)?;
            let _ = writeln!(out, "ci-badges: {}", published.message());
        }
        ["read", file] => {
            let text = badges_branch::read(machine, ".", file)?;
            let _ = write!(out, "{text}");
        }
        ["-h" | "--help", ..] => {
            let _ = writeln!(out, "{USAGE}");
        }
        _ => return Err(Error::Usage),
    }
    Ok(Exit::Success)
}

fn write_badge(path: &Path, badge: &Badge) -> Result<String, Error> {
    let text = serde_json::to_string_pretty(badge).map_err(Error::Serialize)? + "\n";
    fs::write(path, &text).map_err(failed("write", path))?;
    Ok(text)
}

#[derive(Debug, Default)]
pub struct Environment {
    pub results_dir: PathBuf,
    pub planned: Option<String>,
    pub skipped: Option<String>,
    pub host_checks: Option<String>,
    pub lint_result: String,
    pub host: Option<String>,
}

struct Run {
    planned: Option<Vec<PlannedJob>>,
    skipped: Vec<SkippedJob>,
    hosts: HostChecks,
    results: Vec<CheckResult>,
    current_boot: BTreeMap<String, BootTime>,
    lint_passed: bool,
    host: String,
}

impl Run {
    fn of(environment: &Environment) -> Self {
        let results_dir = &environment.results_dir;
        Self {
            planned: json_or_none(environment.planned.as_deref()),
            skipped: json_or_none(environment.skipped.as_deref()).unwrap_or_default(),
            hosts: json_or_none(environment.host_checks.as_deref()).unwrap_or_default(),
            results: results::check_results(results_dir).values,
            current_boot: results::boot_times(&results_dir.join("current/boot-time.json")),
            lint_passed: environment.lint_result == "success",
            host: environment
                .host
                .clone()
                .unwrap_or_else(|| "example".to_owned()),
        }
    }

    fn badges(&self) -> Vec<(&'static str, Badge)> {
        let Some(planned) = &self.planned else {
            return vec![(
                "checks.json",
                Badge::new("checks", "flake does not evaluate", "red"),
            )];
        };

        let jobs = statuses(planned, &self.skipped, &self.results);
        let vm_tests = jobs.iter().filter(|job| job.vm).count();
        let mut badges = vec![
            ("checks.json", self.checks_badge(&jobs)),
            (
                "vm-tests.json",
                Badge::new("vm tests", &vm_tests.to_string(), BADGE_COLOR),
            ),
            ("hosts.json", self.hosts_badge(&jobs)),
        ];
        if let Some(boot) = self.boot_time() {
            badges.push((
                "boot-time.json",
                Badge::new("boot to multi-user", &seconds(boot), BADGE_COLOR),
            ));
        }
        badges
    }

    fn checks_badge(&self, jobs: &[JobStatus]) -> Badge {
        let total = jobs.len() + 1;
        let passing = jobs
            .iter()
            .filter(|job| job.status == Status::Passed)
            .count()
            + usize::from(self.lint_passed);
        if passing == total {
            return Badge::new("checks", &format!("{total}/{total} passing"), "brightgreen");
        }

        Badge::new(
            "checks",
            &format!("{}/{total} failing", total - passing),
            "red",
        )
    }

    fn hosts_badge(&self, jobs: &[JobStatus]) -> Badge {
        let builds = |name: &str, check: &str| {
            check == format!("{name}-toplevel") || check == format!("{name}-sd-image")
        };
        let machines: Vec<bool> = self
            .hosts
            .iter()
            .filter(|(name, checks)| checks.iter().any(|check| builds(name, check)))
            .map(|(name, _)| {
                jobs.iter()
                    .filter(|job| builds(name, job.check))
                    .all(|job| job.status == Status::Passed)
            })
            .collect();
        let built = machines.iter().filter(|built| **built).count();
        if built == machines.len() {
            return Badge::new("hosts", &format!("{built} built"), BADGE_COLOR);
        }

        Badge::new("hosts", &format!("{built}/{} built", machines.len()), "red")
    }

    fn boot_time(&self) -> Option<f64> {
        let booting: Vec<&String> = self
            .hosts
            .iter()
            .filter(|(name, checks)| checks.contains(&format!("{name}-boots")))
            .map(|(name, _)| name)
            .collect();
        let host = booting
            .iter()
            .find(|name| **name == &self.host)
            .or_else(|| booting.first())?;
        let boots = format!("{host}-boots");

        self.results
            .iter()
            .filter(|result| result.check == boots)
            .find_map(|result| result.boot_time?.total)
            .or_else(|| self.current_boot.get(host.as_str())?.total)
    }
}

fn checks(environment: &Environment, out_dir: &Path, out: &mut dyn Write) -> Result<(), Error> {
    fs::create_dir_all(out_dir).map_err(failed("create", out_dir))?;

    for (name, badge) in Run::of(environment).badges() {
        write_badge(&out_dir.join(name), &badge)?;
    }

    let mut names: Vec<String> = fs::read_dir(out_dir)
        .map_err(failed("list", out_dir))?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in names {
        let _ = writeln!(out, "{name}");
    }
    Ok(())
}

fn reproducibility_badge(summary: &str) -> Badge {
    let verdicts: Vec<Verdict> = summary
        .lines()
        .filter_map(|line| Some(Verdict::parse(line)?.1))
        .collect();
    let badge = |message: &str, color: &str| Badge::new("reproducibility", message, color);

    if verdicts.iter().any(|verdict| !verdict.finished()) {
        return badge("not finished", "lightgrey");
    }

    if !verdicts.iter().any(Verdict::rebuilt) {
        return badge("no host", "lightgrey");
    }

    match verdicts
        .iter()
        .filter(|verdict| **verdict == Verdict::Differs)
        .count()
    {
        0 => badge("reproducible", "brightgreen"),
        1 => badge("1 path differs", "orange"),
        differ => badge(&format!("{differ} paths differ"), "orange"),
    }
}

fn reproducibility(summary: &Path, out_dir: &Path, out: &mut dyn Write) -> Result<(), Error> {
    fs::create_dir_all(out_dir).map_err(failed("create", out_dir))?;
    if !summary.is_file() {
        return Err(Error::NoSummary(summary.to_path_buf()));
    }

    let text = fs::read_to_string(summary).map_err(failed("read", summary))?;
    let written = write_badge(
        &out_dir.join("reproducibility.json"),
        &reproducibility_badge(&text),
    )?;
    let _ = write!(out, "{written}");
    Ok(())
}
