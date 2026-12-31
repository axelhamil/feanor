#![expect(clippy::disallowed_methods, clippy::print_stdout)]

use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{self, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use feanor_init::{self as init, Environment, Error, Parsed, Ports};
use feanor_kit::git::remote::UPSTREAM_REPOSITORY;
use feanor_kit::interrupt::Flag;
use feanor_kit::{Console, Exit, Machine, find_in_path};

use super::finish;

pub(crate) fn init_command(args: &[OsString]) -> ExitCode {
    finish("feanor init", run(args))
}

fn run(args: &[OsString]) -> Result<Exit, Error> {
    let flags = match init::parse(args)? {
        Parsed::Run(flags) => flags,
        Parsed::Help => {
            print!("{}", init::USAGE);
            return Ok(Exit::Success);
        }
    };

    let interrupt = Flag::register().map_err(Error::Signals)?;
    let machine = Machine::new(None);
    let mut ports = Ports {
        commands: &machine,
        files: &machine,
        storage: &machine,
        terminal: &mut Console::stdio(Some(interrupt)),
        enter: &enter,
        out: &mut io::stdout(),
    };
    init::init(&flags, &environment(), &mut ports)
}

fn enter(top: &Path) -> io::Result<PathBuf> {
    env::set_current_dir(top)?;
    env::current_dir()
}

fn environment() -> Environment {
    let variable = |name| {
        env::var(name)
            .ok()
            .filter(|value: &String| !value.is_empty())
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    Environment {
        upstream: variable("UPSTREAM").unwrap_or_else(|| UPSTREAM_REPOSITORY.to_owned()),
        runtime_dir: variable("XDG_RUNTIME_DIR").map(PathBuf::from),
        temp_dir: env::temp_dir(),
        language: variable("LC_ALL")
            .or_else(|| variable("LANG"))
            .unwrap_or_default(),
        nix_on_path: find_in_path("nix", env::var("PATH").unwrap_or_default()).is_some(),
        unique: format!("{}-{nanos}", process::id()),
    }
}
