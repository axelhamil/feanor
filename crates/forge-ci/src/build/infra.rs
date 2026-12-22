#![expect(clippy::disallowed_methods)]

use std::fs::{self, File, Permissions};
use std::io::{self, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use forge_kit::ProviderFailure;
use serde_json::Value;
use tempfile::TempDir;

use super::excerpt::excerpt;
use super::{BuildResult, Request, boot_time_of};

fn failed(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> ProviderFailure {
    let path = path.to_path_buf();
    move |source| ProviderFailure {
        action,
        path,
        source,
    }
}

pub(super) struct Work(TempDir);

impl Work {
    pub(super) fn new(temp_dir: &Path, out: &Path) -> Result<Self, ProviderFailure> {
        let work = tempfile::tempdir_in(temp_dir).map_err(failed("create", temp_dir))?;
        fs::create_dir_all(out).map_err(failed("create", out))?;
        Ok(Self(work))
    }

    pub(super) fn log(&self) -> PathBuf {
        self.0.path().join("log")
    }

    pub(super) fn out_paths(&self) -> PathBuf {
        self.0.path().join("out-paths")
    }
}

pub(super) fn excerpt_of(log: &Path) -> Vec<String> {
    File::open(log)
        .and_then(|file| excerpt(BufReader::new(file)))
        .unwrap_or_default()
}

pub(super) fn write_result(path: &Path, result: &BuildResult) -> Result<(), ProviderFailure> {
    serde_json::to_string_pretty(result)
        .map_err(io::Error::from)
        .and_then(|text| fs::write(path, text + "\n"))
        .map_err(failed("write", path))
}

#[derive(Default)]
pub(super) struct Evidence {
    pub(super) boot_time: Value,
    pub(super) screenshots: Vec<String>,
}

pub(super) fn keep_evidence(out_paths: &Path, request: &Request) -> io::Result<Evidence> {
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
