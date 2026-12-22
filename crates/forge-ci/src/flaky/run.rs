#![expect(clippy::disallowed_methods)]

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use forge_kit::{Coded, Commands, Exit, Invocation, Machine, Streams};
use serde_json::Number;

use crate::model::{FlakyRecord, FlakyRun};

const USAGE: &str = "usage: ci-flaky <system> <check> <runs> <out-dir>";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Request {
    system: String,
    check: String,
    runs: u32,
    out: PathBuf,
}

enum Parsed {
    Help,
    Run(Request),
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("ci-flaky: cannot {action}: {source}")]
    Io {
        action: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("ci-flaky: cannot run nix build: {0}")]
    Stream(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Usage => "CI_FLAKY_USAGE",
            Self::Io { .. } => "CI_FLAKY_FILES_PROVIDER_FAILURE",
            Self::Stream(_) => "CI_FLAKY_BUILD_PROVIDER_FAILURE",
        }
    }
}

fn io_error(action: &'static str) -> impl FnOnce(io::Error) -> Error {
    move |source| Error::Io { action, source }
}

fn parse(args: &[OsString]) -> Option<Parsed> {
    if matches!(
        args.first().and_then(|arg| arg.to_str()),
        Some("-h" | "--help")
    ) {
        return Some(Parsed::Help);
    }

    let [system, check, runs, out] = args else {
        return None;
    };
    let runs = runs.to_str()?;
    if !runs.starts_with(|first: char| ('1'..='9').contains(&first))
        || !runs.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }

    Some(Parsed::Run(Request {
        system: system.to_str()?.to_owned(),
        check: check.to_str()?.to_owned(),
        runs: runs.parse().ok()?,
        out: PathBuf::from(out),
    }))
}

pub fn run(
    args: &[OsString],
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    match parse(args).ok_or(Error::Usage)? {
        Parsed::Help => {
            let _ = writeln!(out, "{USAGE}");
        }
        Parsed::Run(request) => measure(machine, machine, &request, out, err)?,
    }
    Ok(Exit::Success)
}

fn only_differs(log: &str) -> bool {
    log.contains("may not be deterministic")
        && !log.contains("error: builder for")
        && !log.contains("error: Cannot build")
}

fn build(installable: &str, rebuild: bool) -> Invocation {
    let mut args = vec!["build", "--no-link", "--print-build-logs"];
    if rebuild {
        args.push("--rebuild");
    }
    args.push(installable);
    Invocation::new("nix", &args)
}

fn measure(
    commands: &dyn Commands,
    streams: &dyn Streams,
    request: &Request,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), Error> {
    let Request {
        system,
        check,
        runs,
        out: results,
    } = request;
    let installable = format!(".#checks.{system}.{check}");
    let work = tempfile::tempdir().map_err(io_error("create a temporary directory"))?;
    let log = work.path().join("log");
    fs::create_dir_all(results).map_err(io_error("create the results directory"))?;

    let _ = writeln!(
        out,
        "ci-flaky: realising {check} once, not counted as a run"
    );
    let mut realised = commands
        .run(&build(&installable, false).attached())
        .is_ok_and(|answer| answer.succeeded());
    if !realised {
        let _ = writeln!(
            err,
            "ci-flaky: {check} did not realise, each run builds it until one passes"
        );
    }

    let mut record = FlakyRecord {
        check: Some(check.clone()),
        system: Some(system.clone()),
        runs: Vec::new(),
    };
    for run in 1..=*runs {
        let start = Instant::now();
        let streamed = streams
            .stream(&build(&installable, realised), &log)
            .map_err(Error::Stream)?;
        let passed = streamed.succeeded || (realised && logged_only_differs(&log));
        realised |= passed;

        record.runs.push(FlakyRun {
            passed,
            seconds: Number::from(start.elapsed().as_secs()),
        });
        let _ = writeln!(
            out,
            "ci-flaky: run {run} of {runs} of {check} passed: {passed}"
        );
    }

    write_record(&results.join(format!("{system}-{check}.json")), &record)
}

fn logged_only_differs(log: &Path) -> bool {
    fs::read(log).is_ok_and(|bytes| only_differs(&String::from_utf8_lossy(&bytes)))
}

fn write_record(path: &Path, record: &FlakyRecord) -> Result<(), Error> {
    let mut text = serde_json::to_string_pretty(record)
        .map_err(|error| io_error("write the result")(error.into()))?;
    text.push('\n');
    fs::write(path, text).map_err(io_error("write the result"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Option<Request> {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        match parse(&args)? {
            Parsed::Run(request) => Some(request),
            Parsed::Help => None,
        }
    }

    #[test]
    fn the_run_count_is_a_positive_number_without_a_leading_zero() {
        assert_eq!(parsed(&["x", "c", "12", "out"]).unwrap().runs, 12);
        for runs in ["0", "05", "-1", "+3", "", "2x"] {
            assert_eq!(parsed(&["x", "c", runs, "out"]), None, "{runs}");
        }
        assert_eq!(parsed(&["x", "c", "5"]), None);
    }

    #[test]
    fn a_log_that_only_differs_counts_as_a_pass() {
        assert!(only_differs(
            "error: derivation '/nix/store/x.drv' may not be deterministic: output differs"
        ));
        assert!(!only_differs(
            "may not be deterministic\nerror: builder for '/nix/store/x.drv' failed"
        ));
        assert!(!only_differs(
            "may not be deterministic\nerror: Cannot build '/nix/store/x.drv'"
        ));
        assert!(!only_differs(
            "error: builder for '/nix/store/x.drv' failed"
        ));
    }
}
