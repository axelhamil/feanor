#![expect(clippy::disallowed_methods)]

use std::fs;
use std::io;
use std::path::Path;

use forge_kit::ProviderFailure;

use super::Error;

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

pub(super) fn create_dir(path: &Path) -> Result<(), Error> {
    fs::create_dir_all(path).map_err(failed("create", path))
}

pub(super) fn write(path: &Path, text: &str) -> Result<(), Error> {
    fs::write(path, text).map_err(failed("write", path))
}

pub(super) fn list(dir: &Path) -> Result<Vec<String>, Error> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map_err(failed("list", dir))?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(names)
}

pub(super) fn read_summary(path: &Path) -> Result<String, Error> {
    if !path.is_file() {
        return Err(Error::NoSummary(path.to_path_buf()));
    }
    fs::read_to_string(path).map_err(failed("read", path))
}
