#![expect(clippy::disallowed_methods)]

use std::io;
use std::process::Command;
use std::time::Duration;

use forge_contracts::plugin::CONTRACT;
use forge_kit::process::{self, Captured};

use crate::infra::find::Plugin;

pub(crate) const CONTRACT_VARIABLE: &str = "FORGE_CONTRACT";

pub(crate) fn ask(
    plugin: &Plugin,
    flag: &str,
    variables: &[(&str, &str)],
    timeout: Duration,
) -> io::Result<Option<Captured>> {
    process::run_within(
        Command::new(&plugin.path)
            .arg(flag)
            .env(CONTRACT_VARIABLE, CONTRACT.to_string())
            .envs(variables.iter().copied()),
        timeout,
    )
}
