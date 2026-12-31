#![expect(clippy::disallowed_methods, clippy::print_stderr, clippy::print_stdout)]

use std::env;
use std::ffi::OsString;
use std::iter;
use std::path::PathBuf;
use std::process::ExitCode;

use feanor_install::{self as install, Config, Error, ParseError, Parsed, Ports};
use feanor_kit::interrupt::Flag;
use feanor_kit::process::privilege;
use feanor_kit::{Coded, Console, Exit, Machine, load_settings};

use super::finish;

pub(crate) fn install_command(args: &[OsString]) -> ExitCode {
    finish("feanor install", run(args))
}

fn run(args: &[OsString]) -> Result<Exit, Error> {
    if !privilege::runs_as_root() {
        let again: Vec<OsString> = iter::once(OsString::from("install"))
            .chain(args.iter().cloned())
            .collect();
        return Err(Error::Sudo(privilege::exec_as_root(&program(), &again)));
    }

    let machine = Machine::new(None);
    let path = env::var_os(install::CONFIG_VARIABLE).map(PathBuf::from);
    let config: Config = load_settings(&machine, path.as_deref())?;
    let options = match install::parse(args) {
        Ok(Parsed::Run(options)) => options,
        Ok(Parsed::Help) => {
            print!("{}", install::usage(&config.host_name));
            return Ok(Exit::Success);
        }
        Err(error @ ParseError::Unknown(_)) => {
            eprint!("{}", install::usage(&config.host_name));
            return Ok(error.exit());
        }
        Err(error @ ParseError::Missing(_)) => return Err(error.into()),
    };

    let interrupt = Flag::register().map_err(Error::Signals)?;
    let mut ports = Ports {
        commands: &machine,
        files: &machine,
        storage: &machine,
        terminal: &mut Console::stdio(Some(interrupt)),
    };
    install::install(&config, &options, &mut ports)
}

fn program() -> PathBuf {
    let argv0 = env::args_os().next().unwrap_or_else(|| "feanor".into());
    match env::var_os("PATH") {
        Some(search_path) => privilege::resolve(&argv0, &search_path),
        None => PathBuf::from(argv0),
    }
}
