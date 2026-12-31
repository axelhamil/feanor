#![expect(clippy::disallowed_methods)]

use std::env;
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::ExitCode;

use feanor_kit::{Exit, Git, Machine};
use feanor_update::{self as update, Error};

use super::finish;

pub(crate) fn update_command(args: &[OsString]) -> ExitCode {
    finish("feanor update", run(args))
}

fn run(args: &[OsString]) -> Result<Exit, Error> {
    let flake = env::var_os(update::FLAKE_VARIABLE).ok_or(Error::NoFlake)?;
    let plan = update::plan(&flake, Path::is_dir, args);

    if let Some(checkout) = &plan.pull {
        let machine = Machine::new(None);
        let git = Git::new(&machine, &checkout.display().to_string());
        let pulled = git.attached(&["pull", "--ff-only"])?;
        if !pulled.succeeded() {
            return Ok(Exit::Child(pulled.exit_code()));
        }
    }

    Err(Error::Switch(update::switch(&plan).exec()))
}
