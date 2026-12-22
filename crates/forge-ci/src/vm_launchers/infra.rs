#![expect(clippy::disallowed_methods)]

use std::fs;
use std::io;
use std::path::Path;

use forge_kit::ProviderFailure;
use walkdir::WalkDir;

use super::scan::Script;

pub(super) fn scripts(modules: &Path) -> Result<Vec<Script>, ProviderFailure> {
    let failed = |path: &Path, source: io::Error| ProviderFailure {
        action: "read",
        path: path.to_path_buf(),
        source,
    };

    let mut scripts = Vec::new();
    for entry in WalkDir::new(modules).sort_by_file_name() {
        let entry = entry.map_err(|error| failed(modules, error.into()))?;
        let path = entry.path();
        if !path.is_file() || path.extension().is_none_or(|extension| extension != "py") {
            continue;
        }
        let relative = path.strip_prefix(modules).unwrap_or(path);
        scripts.push(Script {
            name: relative.display().to_string(),
            text: fs::read_to_string(path).map_err(|source| failed(path, source))?,
        });
    }
    Ok(scripts)
}
