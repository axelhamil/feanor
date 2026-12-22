#![expect(clippy::disallowed_methods)]

use std::env;
use std::process::ExitCode;

use forge_init as init;
use forge_update as update;

pub fn init_command() -> ExitCode {
    let args = update::arguments_after(init::SUBCOMMAND, env::args_os());
    ExitCode::from(init::run(&args))
}
