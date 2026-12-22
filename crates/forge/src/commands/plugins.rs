#![expect(clippy::print_stderr)]

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use forge_plugins as plugins;

pub fn external_command(dirs: &[PathBuf], args: &[OsString]) -> ExitCode {
    let Some((name, rest)) = args.split_first() else {
        return ExitCode::FAILURE;
    };
    let name = name.to_string_lossy();
    let error = match plugins::find(&name, dirs) {
        Ok(plugin) => plugins::exec(&plugin, rest),
        Err(error) => error,
    };
    eprintln!("forge: {error}");
    ExitCode::FAILURE
}
