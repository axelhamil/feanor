#![expect(clippy::disallowed_methods)]

use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use feanor_auto_upgrade::{self as auto_upgrade, Error, Outcome, Overrides, Paths, Ports};
use feanor_kit::{Exit, Machine, load_settings};

use super::finish;

pub(crate) fn auto_upgrade_command() -> ExitCode {
    finish("feanor auto-upgrade", run())
}

fn run() -> Result<Exit, Error> {
    let path = env::var_os(auto_upgrade::CONFIG_VARIABLE).map(PathBuf::from);
    let machine = Machine::new(None);
    let config: auto_upgrade::Config = load_settings(&machine, path.as_deref())?;
    let ports = Ports {
        commands: &machine,
        streams: &machine,
        clock: &machine,
        accounts: &machine,
        files: &machine,
        storage: &machine,
    };
    let outcome = auto_upgrade::run(
        &config,
        &ports,
        &Paths::default(),
        &overrides_from_env(),
        &mut io::stdout().lock(),
        &mut io::stderr(),
    )?;
    if outcome == Some(Outcome::Failed) {
        return Ok(Exit::Failure);
    }
    Ok(Exit::Success)
}

fn overrides_from_env() -> Overrides {
    let variable = |name| env::var(name).ok().filter(|value| !value.is_empty());
    Overrides {
        current_rev: variable("CURRENT_REV"),
        next_rev: variable("NEXT_REV"),
        next_did_not_start: variable("NEXT_DID_NOT_START"),
    }
}
