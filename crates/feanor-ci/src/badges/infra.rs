#![expect(clippy::disallowed_methods)]

use std::fs;
use std::path::Path;

use feanor_kit::ProviderFailure;

use super::Error;

pub(super) fn create_dir(path: &Path) -> Result<(), Error> {
    fs::create_dir_all(path).map_err(ProviderFailure::of("create", path))?;
    Ok(())
}

pub(super) fn write(path: &Path, text: &str) -> Result<(), Error> {
    fs::write(path, text).map_err(ProviderFailure::of("write", path))?;
    Ok(())
}

pub(super) fn list(dir: &Path) -> Result<Vec<String>, Error> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map_err(ProviderFailure::of("list", dir))?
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
    Ok(fs::read_to_string(path).map_err(ProviderFailure::of("read", path))?)
}
