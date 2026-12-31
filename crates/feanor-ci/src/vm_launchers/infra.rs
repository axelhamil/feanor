#![expect(clippy::disallowed_methods)]

use std::fs;
use std::path::Path;

use feanor_kit::ProviderFailure;
use walkdir::WalkDir;

use super::scan::Script;

const SCANNED: [&str; 4] = ["hosts", "lib", "modules", "tooling"];

pub(super) fn scripts(flake: &Path) -> Result<Vec<Script>, ProviderFailure> {
    let mut scripts = Vec::new();
    let entries = SCANNED
        .iter()
        .flat_map(|dir| WalkDir::new(flake.join(dir)).sort_by_file_name());
    for entry in entries {
        let entry = entry.map_err(|error| ProviderFailure::of("read", flake)(error.into()))?;
        let path = entry.path();
        if !path.is_file() || path.extension().is_none_or(|extension| extension != "py") {
            continue;
        }
        let relative = path.strip_prefix(flake).unwrap_or(path);
        scripts.push(Script {
            name: relative.display().to_string(),
            text: fs::read_to_string(path).map_err(ProviderFailure::of("read", path))?,
        });
    }
    Ok(scripts)
}
