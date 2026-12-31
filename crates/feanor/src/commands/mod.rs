pub(crate) mod agent;
pub(crate) mod auto_upgrade;
pub(crate) mod check_docs;
pub(crate) mod doctor;
pub(crate) mod dual_boot;
pub(crate) mod enroll;
pub(crate) mod init;
pub(crate) mod install;
pub(crate) mod plugins;
pub(crate) mod update;
pub(crate) mod upstream;

use std::io;
use std::process::ExitCode;

use feanor_kit::{Coded, Exit, report};

fn finish(prefix: &str, done: Result<Exit, impl Coded>) -> ExitCode {
    done.unwrap_or_else(|error| report(prefix, &error, &mut io::stderr()))
        .into()
}
