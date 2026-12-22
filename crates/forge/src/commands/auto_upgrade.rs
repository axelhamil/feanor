#![expect(clippy::disallowed_methods, clippy::print_stderr)]

use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use forge_auto_upgrade::{self as auto_upgrade, Outcome, Overrides, Paths, Ports};
use forge_kit::{Machine, load_settings};

pub fn auto_upgrade_command() -> ExitCode {
    let path = env::var_os(auto_upgrade::CONFIG_VARIABLE).map(PathBuf::from);
    let config: auto_upgrade::Config = match load_settings(path.as_deref()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("forge auto-upgrade: {error}");
            return ExitCode::FAILURE;
        }
    };

    let machine = Machine;
    let ports = Ports {
        commands: &machine,
        streams: &machine,
        clock: &machine,
        accounts: &machine,
        files: &machine,
    };
    match auto_upgrade::run(
        &config,
        &ports,
        &Paths::default(),
        &overrides_from_env(),
        &mut io::stdout().lock(),
    ) {
        Ok(Some(Outcome::Failed)) => ExitCode::FAILURE,
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("forge auto-upgrade: {error}");
            ExitCode::FAILURE
        }
    }
}

fn overrides_from_env() -> Overrides {
    let variable = |name| env::var(name).ok().filter(|value| !value.is_empty());
    Overrides {
        current_rev: variable("CURRENT_REV"),
        next_rev: variable("NEXT_REV"),
        next_did_not_start: variable("NEXT_DID_NOT_START"),
    }
}
