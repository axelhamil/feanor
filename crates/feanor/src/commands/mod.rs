#![expect(clippy::disallowed_methods)]

pub(crate) mod agent;
pub(crate) mod auto_upgrade;
pub(crate) mod check_docs;
pub(crate) mod doctor;
pub(crate) mod dual_boot;
pub(crate) mod enroll;
pub(crate) mod init;
pub(crate) mod install;
pub(crate) mod plugins;
pub(crate) mod setup;
pub(crate) mod update;
pub(crate) mod upstream;

use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use feanor_kit::process::privilege;
use feanor_kit::{Coded, Exit, report};

fn finish(prefix: &str, done: Result<Exit, impl Coded>) -> ExitCode {
    done.unwrap_or_else(|error| report(prefix, &error, &mut io::stderr()))
        .into()
}

fn program() -> PathBuf {
    let argv0 = env::args_os().next().unwrap_or_else(|| "feanor".into());
    match env::var_os("PATH") {
        Some(search_path) => privilege::resolve(&argv0, &search_path),
        None => PathBuf::from(argv0),
    }
}
