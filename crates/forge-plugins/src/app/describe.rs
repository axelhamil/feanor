#![expect(clippy::disallowed_methods)]

use std::io::{self, Write};
use std::process::Command;
use std::time::Duration;

use forge_contracts::plugin::{CONTRACT, Description};
use forge_kit::process;

use crate::app::find::Plugin;
use crate::domain::describe::parse_description;
use crate::error::PluginError;

pub const CONTRACT_VARIABLE: &str = "FORGE_CONTRACT";
pub const DESCRIBE_FLAG: &str = "--forge-describe";
pub const DESCRIBE_TIMEOUT: Duration = Duration::from_secs(2);

pub fn describe(plugin: &Plugin, timeout: Duration) -> Result<Description, PluginError> {
    let spawn_error = |source| PluginError::Spawn {
        path: plugin.path.clone(),
        source,
    };
    let captured = process::run_within(
        Command::new(&plugin.path)
            .arg(DESCRIBE_FLAG)
            .env(CONTRACT_VARIABLE, CONTRACT.to_string()),
        timeout,
    )
    .map_err(spawn_error)?;

    let Some(captured) = captured else {
        return Err(PluginError::DescribeTimedOut {
            path: plugin.path.clone(),
            timeout,
        });
    };
    if captured.overflowed {
        return Err(PluginError::DescribeTooLong {
            path: plugin.path.clone(),
        });
    }
    let _ = io::stderr().write_all(&captured.stderr);
    if !captured.status.success() {
        return Err(PluginError::DescribeFailed {
            path: plugin.path.clone(),
            status: captured.status,
        });
    }

    parse_description(&plugin.path, &captured.stdout)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::app::find::tests::command;

    #[test]
    fn a_describe_that_never_answers_is_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let plugin = Plugin {
            name: "sleepy".to_owned(),
            path: command(dir.path(), "forge-sleepy", "exec sleep 30"),
        };
        let started = Instant::now();

        let error = describe(&plugin, Duration::from_millis(200)).unwrap_err();

        assert!(
            matches!(error, PluginError::DescribeTimedOut { .. }),
            "{error}"
        );
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
