#![expect(clippy::disallowed_methods)]

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use forge_dual_boot as dual_boot;
use forge_kit::Machine;
use forge_update as update;

use super::finish;

pub fn dual_boot_command() -> ExitCode {
    let args = update::arguments_after(dual_boot::SUBCOMMAND, env::args_os());
    let config_path = |variable: &str| env::var_os(variable).map(PathBuf::from);
    let machine = Machine::new(None);
    finish(
        "forge dual-boot",
        dual_boot::run(&args, &config_path, &machine),
    )
}
