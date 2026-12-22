#![expect(clippy::disallowed_methods)]

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use forge_install as install;
use forge_update as update;

pub fn install_command() -> ExitCode {
    let args = update::arguments_after(install::SUBCOMMAND, env::args_os());
    let path = env::var_os(install::CONFIG_VARIABLE).map(PathBuf::from);
    ExitCode::from(install::run(&args, path.as_deref()))
}
