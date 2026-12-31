#![expect(clippy::disallowed_methods)]

use std::env;
use std::ffi::OsString;
use std::io;
use std::process::ExitCode;

use feanor_apps::stow::{self, Environment};
use feanor_kit::Machine;

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let user = env::var("USER").unwrap_or_default();
    ExitCode::from(stow::run(
        &Machine::new(None),
        &args,
        Environment {
            user: &user,
            out: io::stdout(),
            err: io::stderr(),
        },
    ))
}
