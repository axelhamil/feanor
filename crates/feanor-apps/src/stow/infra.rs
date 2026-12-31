#![expect(clippy::disallowed_methods)]

use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::Path;

pub(super) fn is_directory(path: &Path) -> bool {
    path.is_dir()
}

pub(super) fn mirrors_home(directory: &Path) -> bool {
    let Ok(entries) = fs::read_dir(directory) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name();
        let name = name.as_bytes();
        name.starts_with(b".") && name != b".git" && !name.starts_with(b".stow")
    })
}

pub(super) fn top_level_directories(directory: &Path) -> Vec<OsString> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut names: Vec<OsString> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name())
        .filter(|name| !name.as_bytes().starts_with(b"."))
        .collect();
    names.sort();
    names
}

pub(super) fn replace_link(dir: &Path, link: &Path, target: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    if fs::symlink_metadata(link).is_ok_and(|metadata| !metadata.is_dir()) {
        fs::remove_file(link)?;
    }
    symlink(target, link)
}

pub(super) fn recorded(state: &Path) -> Vec<u8> {
    fs::read(state).unwrap_or_default()
}

pub(super) fn write_record(dir: &Path, state: &Path, lines: &[u8]) -> io::Result<()> {
    if !dir.as_os_str().is_empty() {
        fs::create_dir_all(dir)?;
    }
    fs::write(state, lines)
}
