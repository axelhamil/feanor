#![expect(clippy::disallowed_methods, clippy::print_stderr)]

use std::env;
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::ExitCode;

use forge_kit::{Git, Machine};
use forge_update as update;

pub fn update_command(args: &[OsString]) -> ExitCode {
    let Some(flake) = env::var_os(update::FLAKE_VARIABLE) else {
        eprintln!(
            "forge update: {} is not set: give this host a `flake` field to update from",
            update::FLAKE_VARIABLE
        );
        return ExitCode::FAILURE;
    };
    let plan = update::plan(&flake, Path::is_dir, args);

    if let Some(checkout) = &plan.pull {
        let machine = Machine;
        let pulled =
            Git::new(&machine, &checkout.display().to_string()).attached(&["pull", "--ff-only"]);
        if !pulled.success {
            if !pulled.stderr.is_empty() {
                eprintln!("forge update: {}", pulled.stderr);
            }
            return ExitCode::from(pulled.exit_code());
        }
    }

    let error = update::switch(&plan).exec();
    eprintln!("forge update: cannot run nh: {error}");
    ExitCode::FAILURE
}
