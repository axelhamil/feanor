#![expect(clippy::disallowed_methods)]

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

use forge_kit::is_executable;

use crate::error::PluginError;

pub const COMMANDS_PATH_VARIABLE: &str = "FORGE_COMMANDS_PATH";
const PREFIX: &str = "forge-";

#[derive(Debug, Clone)]
pub struct Plugin {
    pub name: String,
    pub path: PathBuf,
}

#[must_use]
pub fn search_dirs() -> Vec<PathBuf> {
    [COMMANDS_PATH_VARIABLE, "PATH"]
        .iter()
        .filter_map(env::var_os)
        .flat_map(|value| env::split_paths(&value).collect::<Vec<_>>())
        .filter(|dir| !dir.as_os_str().is_empty())
        .collect()
}

pub fn find(name: &str, dirs: &[PathBuf]) -> Result<Plugin, PluginError> {
    if !is_valid_name(name) {
        return Err(PluginError::InvalidName(name.to_owned()));
    }
    dirs.iter()
        .map(|dir| dir.join(format!("{PREFIX}{name}")))
        .find(|path| is_executable(path))
        .map(|path| Plugin {
            name: name.to_owned(),
            path,
        })
        .ok_or_else(|| PluginError::Unknown(name.to_owned()))
}

fn is_valid_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && characters
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

#[must_use]
pub fn list(dirs: &[PathBuf], builtins: &[String]) -> Vec<Plugin> {
    let mut plugins = BTreeMap::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name
                .to_str()
                .and_then(|name| name.strip_prefix(PREFIX))
            else {
                continue;
            };
            if !is_valid_name(name) || builtins.iter().any(|builtin| builtin == name) {
                continue;
            }
            let path = entry.path();
            if plugins.contains_key(name) || !is_executable(&path) {
                continue;
            }
            plugins.insert(
                name.to_owned(),
                Plugin {
                    name: name.to_owned(),
                    path,
                },
            );
        }
    }
    plugins.into_values().collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use super::*;

    pub(crate) fn command(dir: &Path, relative: &str, script: &str) -> PathBuf {
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn a_name_with_a_path_is_refused_before_any_search() {
        let dir = tempfile::tempdir().unwrap();
        command(dir.path(), "forge-sub/evil", "exit 0");
        command(dir.path(), "y", "exit 0");
        let dirs = [dir.path().join("x")];

        for name in ["sub/evil", "x/../../y", "-flag", ""] {
            let error = find(name, &[dir.path().to_path_buf()]).unwrap_err();
            assert!(
                matches!(error, PluginError::InvalidName(_)),
                "{name}: {error}"
            );
            assert!(matches!(
                find(name, &dirs).unwrap_err(),
                PluginError::InvalidName(_)
            ));
        }
    }

    #[test]
    fn a_valid_name_finds_its_command() {
        let dir = tempfile::tempdir().unwrap();
        let path = command(dir.path(), "forge-hello_2", "exit 0");

        let plugin = find("hello_2", &[dir.path().to_path_buf()]).unwrap();

        assert_eq!(plugin.path, path);
    }
}
