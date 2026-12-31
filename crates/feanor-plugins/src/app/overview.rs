use std::path::PathBuf;

use crate::app::describe::{DESCRIBE_TIMEOUT, describe};
use crate::infra::find::{COMMANDS_PATH_VARIABLE, list};

#[must_use]
pub fn overview(dirs: &[PathBuf], builtins: &[String]) -> String {
    let plugins = list(dirs, builtins);
    if plugins.is_empty() {
        return format!(
            "External commands: none; a feanor-<name> program in {COMMANDS_PATH_VARIABLE} or PATH runs as `feanor <name>`."
        );
    }

    let width = plugins
        .iter()
        .map(|plugin| plugin.name.len())
        .max()
        .unwrap_or(0);
    let lines: Vec<String> = plugins
        .iter()
        .map(|plugin| {
            let summary = describe(plugin, DESCRIBE_TIMEOUT).map_or_else(
                |error| format!("unusable: {error}"),
                |description| description.summary,
            );
            format!("  {:width$}  {summary}", plugin.name)
        })
        .collect();
    format!("External commands:\n{}", lines.join("\n"))
}
