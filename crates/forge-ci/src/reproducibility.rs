#![expect(clippy::disallowed_methods)]

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use forge_kit::{Coded, Commands, Exit, Invocation, Machine, Streams};

use crate::jobs::EVALUATION_TIMEOUT;
use crate::model::{REPRODUCIBILITY_HEADING, REPRODUCIBILITY_INTRO, Verdict};

const USAGE: &str = "usage: reproducibility [<host>...]";
const LOG_LINES: usize = 20;
const DIFF_LINES: usize = 200;
const DIFFOSCOPE_TIMEOUT: Duration = Duration::from_mins(240);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("reproducibility: {0} failed")]
    Hosts(String),
    #[error("reproducibility: {0} printed no list of hosts")]
    HostsInvalid(String),
    #[error("reproducibility: cannot {action}: {source}")]
    Io {
        action: &'static str,
        #[source]
        source: io::Error,
    },
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Usage => "CI_REPRODUCIBILITY_USAGE",
            Self::Hosts(_) => "CI_REPRODUCIBILITY_HOSTS_PROVIDER_FAILURE",
            Self::HostsInvalid(_) => "CI_REPRODUCIBILITY_HOSTS_INVALID",
            Self::Io { .. } => "CI_REPRODUCIBILITY_FILES_PROVIDER_FAILURE",
        }
    }
}

fn io_error(action: &'static str) -> impl FnOnce(io::Error) -> Error {
    move |source| Error::Io { action, source }
}

fn hosts(commands: &dyn Commands) -> Result<Vec<String>, Error> {
    let invocation = Invocation::new(
        "nix",
        &[
            "eval",
            "--impure",
            "--json",
            ".#ci.hosts",
            "--apply",
            "hosts: hosts.${builtins.currentSystem}",
        ],
    )
    .timeout(EVALUATION_TIMEOUT)
    .loud();
    let answer = commands.run(&invocation).unwrap_or_default();
    if !answer.succeeded() {
        return Err(Error::Hosts(invocation.command_line()));
    }
    serde_json::from_str(&answer.stdout).map_err(|_| Error::HostsInvalid(invocation.command_line()))
}

fn lines_of(file: &Path) -> Vec<String> {
    let text = fs::read(file)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    text.lines().map(|line| format!("{line}\n")).collect()
}

fn tail(log: &Path, lines: usize) -> String {
    let all = lines_of(log);
    all.get(all.len().saturating_sub(lines)..)
        .unwrap_or_default()
        .concat()
}

fn head(file: &Path, lines: usize) -> String {
    let all = lines_of(file);
    all.get(..all.len().min(lines)).unwrap_or_default().concat()
}

fn remove(path: &Path) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    let _ = if metadata.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
}

struct Checker<'a> {
    commands: &'a dyn Commands,
    streams: &'a dyn Streams,
    work: PathBuf,
}

enum Checked {
    Verdict(Verdict),
    Failed(Verdict, String),
    Differs(String),
}

impl Checker<'_> {
    fn check(&self, host: &str) -> Result<Checked, Error> {
        let installable = format!(".#nixosConfigurations.{host}.config.system.build.toplevel");
        let build_log = self.work.join("build.log");
        let Some(path) = self.build(&installable, &build_log)? else {
            return Ok(Checked::Failed(
                Verdict::NotBuilt,
                tail(&build_log, LOG_LINES),
            ));
        };

        let check = PathBuf::from(format!("{path}.check"));
        remove(&check);
        if fs::symlink_metadata(&check).is_ok() {
            return Ok(Checked::Failed(Verdict::LeftOver(path), String::new()));
        }

        let rebuild_log = self.work.join("rebuild.log");
        if self.rebuild(&installable, &rebuild_log)? {
            return Ok(Checked::Verdict(Verdict::Identical));
        }

        if fs::symlink_metadata(&check).is_err() {
            return Ok(Checked::Failed(
                Verdict::NotFinished,
                tail(&rebuild_log, LOG_LINES),
            ));
        }
        Ok(Checked::Differs(self.diff(host, &path, &check)))
    }

    fn build(&self, installable: &str, log: &Path) -> Result<Option<String>, Error> {
        let out_paths = self.work.join("out-paths");
        let nix_build = Invocation::new(
            "nix",
            &["build", "--no-link", "--print-out-paths", installable],
        )
        .stdout_to(&out_paths)
        .discard_output();
        let built = self
            .streams
            .stream(&nix_build, log)
            .map_err(io_error("run nix build"))?;
        if !built.succeeded {
            return Ok(None);
        }

        let path = fs::read_to_string(&out_paths)
            .map_err(io_error("read the output path of nix build"))?;
        Ok(Some(path.trim_end_matches('\n').to_owned()))
    }

    fn rebuild(&self, installable: &str, log: &Path) -> Result<bool, Error> {
        let nix_rebuild = Invocation::new(
            "nix",
            &[
                "build",
                "--no-link",
                "--rebuild",
                "--keep-failed",
                installable,
            ],
        )
        .discard_output();
        let rebuilt = self
            .streams
            .stream(&nix_rebuild, log)
            .map_err(io_error("run nix build --rebuild"))?;
        Ok(rebuilt.succeeded)
    }

    fn diff(&self, host: &str, path: &str, check: &Path) -> String {
        let diff = self.work.join(format!("{host}.diff"));
        let diffoscope = Invocation::new(
            "diffoscope",
            &[
                "--text",
                &diff.display().to_string(),
                "--exclude-directory-metadata=yes",
                path,
                &check.display().to_string(),
            ],
        )
        .timeout(DIFFOSCOPE_TIMEOUT)
        .loud();
        let _ = self.commands.run(&diffoscope);
        head(&diff, DIFF_LINES)
    }
}

fn differs(host: &str, diff: &str) -> String {
    format!(
        "{}\n\n<details>\n<summary>diffoscope of {host}, first {DIFF_LINES} lines</summary>\n\n```\n{diff}```\n</details>\n\n",
        Verdict::Differs.line(host)
    )
}

fn compare(
    commands: &dyn Commands,
    streams: &dyn Streams,
    hosts: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<bool, Error> {
    let work = tempfile::tempdir().map_err(io_error("create a temporary directory"))?;
    let checker = Checker {
        commands,
        streams,
        work: work.path().to_owned(),
    };

    let _ = write!(
        out,
        "{REPRODUCIBILITY_HEADING}\n\n{REPRODUCIBILITY_INTRO}\n\n"
    );
    let mut ok = true;
    for host in hosts {
        match checker.check(host)? {
            Checked::Verdict(verdict) => {
                let _ = writeln!(out, "{}", verdict.line(host));
            }
            Checked::Failed(verdict, log) => {
                let _ = writeln!(out, "{}", verdict.line(host));
                let _ = write!(err, "{log}");
                ok = false;
            }
            Checked::Differs(diff) => {
                let _ = write!(out, "{}", differs(host, &diff));
            }
        }
        let _ = out.flush();
    }
    Ok(ok)
}

pub fn run(
    args: &[OsString],
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    let first = args.first().and_then(|arg| arg.to_str());
    if matches!(first, Some("-h" | "--help")) {
        let _ = writeln!(out, "{USAGE}");
        return Ok(Exit::Success);
    }
    if first.is_some_and(|arg| arg.starts_with('-')) {
        return Err(Error::Usage);
    }

    let hosts = if args.is_empty() {
        hosts(machine)?
    } else {
        args.iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    };
    if compare(machine, machine, &hosts, out, err)? {
        return Ok(Exit::Success);
    }
    Ok(Exit::Failure)
}
