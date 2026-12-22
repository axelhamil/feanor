#![expect(clippy::disallowed_methods)]

use std::env;
use std::process::ExitCode;

use forge_kit::Machine;
use forge_update as update;
use forge_upstream as upstream;

use super::finish;

pub fn upstream_command() -> ExitCode {
    let args = update::arguments_after(upstream::SUBCOMMAND, env::args_os());
    finish("forge upstream", upstream::run(&args, &Machine::new(None)))
}
