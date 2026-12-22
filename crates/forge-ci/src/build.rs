#![expect(clippy::disallowed_methods)]

pub mod excerpt;

use std::env;
use std::ffi::OsString;
use std::fs::{self, File, Permissions};
use std::io::{self, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use forge_kit::{Coded, Exit, Invocation, Machine, ProviderFailure, Streams};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::model::Status;
use excerpt::excerpt;

const USAGE: &str = "usage: ci-build <system> <check> <out-dir> [--base-input <input> --base <flake-ref>]
  BASE_INPUT with BASE_SHA stands for --base-input $BASE_INPUT --base github:$GITHUB_REPOSITORY/$BASE_SHA";

const NO_REVISION: &str = "/0000000000000000000000000000000000000000";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Request {
    system: String,
    check: String,
    out: PathBuf,
    base: Option<Base>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Base {
    input: String,
    flake: String,
}

#[derive(Debug, Default)]
struct Environment {
    base_input: Option<String>,
    base_sha: String,
    repository: String,
}

impl Environment {
    fn read() -> Self {
        Self {
            base_input: env::var("BASE_INPUT").ok(),
            base_sha: env::var("BASE_SHA").unwrap_or_default(),
            repository: env::var("GITHUB_REPOSITORY").unwrap_or_default(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("ci-build: {0}")]
    Files(#[from] ProviderFailure),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Usage => "CI_BUILD_USAGE",
            Self::Files(_) => "CI_BUILD_FILES_PROVIDER_FAILURE",
        }
    }
}

fn failed(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> ProviderFailure {
    let path = path.to_path_buf();
    move |source| ProviderFailure {
        action,
        path,
        source,
    }
}

#[derive(Serialize)]
struct BuildResult<'a> {
    check: &'a str,
    system: &'a str,
    outcome: Status,
    excerpt: Vec<String>,
    #[serde(rename = "bootTime")]
    boot_time: Value,
    screenshots: Vec<String>,
}

#[derive(Default)]
struct Evidence {
    boot_time: Value,
    screenshots: Vec<String>,
}

pub fn run(
    args: &[OsString],
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    let request = parse(args, &Environment::read()).ok_or(Error::Usage)?;
    let invocation = request.nix_build(out);
    if build(machine, &request, &invocation, err)? {
        return Ok(Exit::Success);
    }
    Ok(Exit::Failure)
}

fn parse(args: &[OsString], environment: &Environment) -> Option<Request> {
    let args: Vec<&str> = args.iter().map(|arg| arg.to_str()).collect::<Option<_>>()?;
    let [system, check, out, options @ ..] = args.as_slice() else {
        return None;
    };

    let mut base = "";
    let mut base_input = "";
    let mut options = options.iter();
    while let Some(&option) = options.next() {
        let value = match option {
            "--base" | "--base-input" => *options.next()?,
            _ => return None,
        };
        if option == "--base" {
            base = value;
        } else {
            base_input = value;
        }
    }

    let from_environment;
    if base_input.is_empty()
        && let Some(input) = environment
            .base_input
            .as_deref()
            .filter(|input| !input.is_empty())
    {
        base_input = input;
        from_environment = format!("github:{}/{}", environment.repository, environment.base_sha);
        base = &from_environment;
    }

    if base.is_empty() != base_input.is_empty() {
        return None;
    }

    Some(Request {
        system: (*system).to_owned(),
        check: (*check).to_owned(),
        out: PathBuf::from(out),
        base: (!base.is_empty()).then(|| Base {
            input: base_input.to_owned(),
            flake: base.to_owned(),
        }),
    })
}

impl Request {
    fn nix_build(&self, out: &mut dyn Write) -> Invocation {
        let mut args = vec![
            "build",
            "--no-link",
            "--print-build-logs",
            "--print-out-paths",
        ];
        if let Some(Base { input, flake }) = &self.base {
            if flake.ends_with(NO_REVISION) {
                let _ = writeln!(
                    out,
                    "{} has no base revision ({flake}), it runs against its locked {input}",
                    self.check
                );
            } else {
                let _ = writeln!(out, "{} runs against {flake} as {input}", self.check);
                args.extend(["--override-input", input, flake]);
            }
        }
        let installable = format!(".#checks.{}.{}", self.system, self.check);
        args.push(&installable);
        Invocation::new("nix", &args)
    }

    fn result_file(&self) -> PathBuf {
        self.out
            .join(format!("{}-{}.json", self.system, self.check))
    }
}

fn build(
    streams: &dyn Streams,
    request: &Request,
    nix_build: &Invocation,
    err: &mut dyn Write,
) -> Result<bool, ProviderFailure> {
    let work = tempfile::tempdir().map_err(failed("create", &env::temp_dir()))?;
    fs::create_dir_all(&request.out).map_err(failed("create", &request.out))?;

    let log = work.path().join("log");
    let out_paths = work.path().join("out-paths");
    let nix_build = nix_build.clone().stdout_to(&out_paths);
    let passed = match streams.stream(&nix_build, &log) {
        Ok(streamed) => streamed.succeeded,
        Err(error) => {
            let _ = writeln!(err, "ci-build: cannot run nix: {error}");
            false
        }
    };

    let result = if passed {
        passed_result(request, &out_paths, err)
    } else {
        failed_result(request, &log)
    };
    write_result(&request.result_file(), &result)?;
    Ok(passed)
}

fn passed_result<'a>(
    request: &'a Request,
    out_paths: &Path,
    err: &mut dyn Write,
) -> BuildResult<'a> {
    let evidence = keep_evidence(out_paths, request).unwrap_or_else(|_| {
        let _ = writeln!(
            err,
            "ci-build: the boot time, measures or screenshots of {} could not be kept, the check still passed",
            request.check
        );
        Evidence::default()
    });
    BuildResult {
        check: &request.check,
        system: &request.system,
        outcome: Status::Passed,
        excerpt: Vec::new(),
        boot_time: evidence.boot_time,
        screenshots: evidence.screenshots,
    }
}

fn failed_result<'a>(request: &'a Request, log: &Path) -> BuildResult<'a> {
    BuildResult {
        check: &request.check,
        system: &request.system,
        outcome: Status::Failed,
        excerpt: File::open(log)
            .and_then(|file| excerpt(BufReader::new(file)))
            .unwrap_or_default(),
        boot_time: Value::Null,
        screenshots: Vec::new(),
    }
}

fn write_result(path: &Path, result: &BuildResult) -> Result<(), ProviderFailure> {
    serde_json::to_string_pretty(result)
        .map_err(io::Error::from)
        .and_then(|text| fs::write(path, text + "\n"))
        .map_err(failed("write", path))
}

fn keep_evidence(out_paths: &Path, request: &Request) -> io::Result<Evidence> {
    let paths = fs::read_to_string(out_paths)?;
    let path = Path::new(paths.lines().next().unwrap_or_default());
    if path.as_os_str().is_empty() || !path.is_dir() {
        return Ok(Evidence::default());
    }

    let mut evidence = Evidence::default();
    let boot_time = path.join("boot-time.json");
    if boot_time.is_file() {
        evidence.boot_time = boot_time_of(&fs::read_to_string(boot_time)?)?;
    }

    let perf = path.join("perf.json");
    if perf.is_file() {
        let dir = request.out.join("perf");
        fs::create_dir_all(&dir)?;
        install(&perf, &dir.join(format!("{}.json", request.system)))?;
    }

    let screenshots = screenshots(path)?;
    if screenshots.is_empty() {
        return Ok(evidence);
    }
    let dir = request.out.join("screenshots");
    fs::create_dir_all(&dir)?;
    for name in &screenshots {
        let target = format!("{}-{}-{name}", request.system, request.check);
        install(&path.join(name), &dir.join(target))?;
    }
    evidence.screenshots = screenshots;
    Ok(evidence)
}

fn boot_time_of(text: &str) -> io::Result<Value> {
    let time: Value = serde_json::from_str(text)?;
    let time = match time {
        Value::Object(time) => time,
        Value::Null => Map::new(),
        _ => return Err(io::Error::other("the boot time is not an object")),
    };
    let field = |name: &str| time.get(name).cloned().unwrap_or(Value::Null);
    let mut kept = Map::new();
    kept.insert("total".to_owned(), field("total"));
    kept.insert("userspace".to_owned(), field("userspace"));
    Ok(Value::Object(kept))
}

fn screenshots(path: &Path) -> io::Result<Vec<String>> {
    let mut names: Vec<String> = fs::read_dir(path)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file() && path.extension().is_some_and(|extension| extension == "png")
        })
        .filter_map(|path| path.file_name()?.to_str().map(str::to_owned))
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    Ok(names)
}

fn install(source: &Path, target: &Path) -> io::Result<()> {
    fs::copy(source, target)?;
    fs::set_permissions(target, Permissions::from_mode(0o644))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_arguments_win_over_the_environment() {
        let environment = Environment {
            base_input: Some("migration-base".to_owned()),
            base_sha: "0123abc".to_owned(),
            repository: "owner/repo".to_owned(),
        };
        let request = parse(
            &args(&[
                "x",
                "c",
                "out",
                "--base-input",
                "other",
                "--base",
                "path:/b",
            ]),
            &environment,
        )
        .unwrap();
        assert_eq!(
            request.base,
            Some(Base {
                input: "other".to_owned(),
                flake: "path:/b".to_owned(),
            })
        );
    }

    #[test]
    fn an_empty_base_and_input_stand_for_no_base() {
        let request = parse(
            &args(&["x", "c", "out", "--base", "", "--base-input", ""]),
            &Environment::default(),
        )
        .unwrap();
        assert_eq!(request.base, None);
    }

    #[test]
    fn the_boot_time_keeps_its_total_and_userspace_only() {
        assert_eq!(
            boot_time_of(r#"{"total":7.04,"kernel":1}"#).unwrap(),
            serde_json::json!({"total": 7.04, "userspace": null})
        );
        assert!(boot_time_of("[1]").is_err());
        assert!(boot_time_of("not json").is_err());
    }
}
