use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use feanor_plugins as plugins;

use super::finish;

pub(crate) fn external_command(dirs: &[PathBuf], args: &[OsString]) -> ExitCode {
    let Some((name, rest)) = args.split_first() else {
        return ExitCode::FAILURE;
    };
    let name = name.to_string_lossy();
    let error = match plugins::find(&name, dirs) {
        Ok(plugin) => plugins::exec(&plugin, rest),
        Err(error) => error,
    };
    finish("feanor", Err(error))
}
