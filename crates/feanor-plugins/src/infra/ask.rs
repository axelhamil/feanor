#![expect(clippy::disallowed_methods)]

use std::io;
use std::process::Command;
use std::time::Duration;

use feanor_contracts::plugin::CONTRACT;
use feanor_kit::process::{self, Captured};

use crate::infra::find::Plugin;

pub(crate) const CONTRACT_VARIABLE: &str = "FEANOR_CONTRACT";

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
