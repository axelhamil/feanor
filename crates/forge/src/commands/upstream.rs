#![expect(clippy::disallowed_methods)]

use std::env;
use std::process::ExitCode;

use forge_update as update;
use forge_upstream as upstream;

pub fn upstream_command() -> ExitCode {
    let args = update::arguments_after(upstream::SUBCOMMAND, env::args_os());
    ExitCode::from(upstream::run(&args))
}
