pub mod auto_upgrade;
pub mod check_docs;
pub mod doctor;
pub mod dual_boot;
pub mod enroll;
pub mod init;
pub mod install;
pub mod plugins;
pub mod update;
pub mod upstream;

use std::io;
use std::process::ExitCode;

use forge_kit::{Coded, Exit, report};

fn finish(prefix: &str, done: Result<Exit, impl Coded>) -> ExitCode {
    done.unwrap_or_else(|error| report(prefix, &error, &mut io::stderr()))
        .into()
}
