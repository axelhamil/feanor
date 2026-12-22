#![expect(clippy::disallowed_methods)]

use std::env;
use std::process::ExitCode;

use forge_init as init;
use forge_kit::Machine;
use forge_update as update;

use super::finish;

pub fn init_command() -> ExitCode {
    let args = update::arguments_after(init::SUBCOMMAND, env::args_os());
    finish("forge init", init::run(&args, &Machine::new(None)))
}
