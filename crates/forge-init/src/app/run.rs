#![expect(clippy::disallowed_methods, clippy::print_stdout)]

use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use forge_kit::git::remote::UPSTREAM_REPOSITORY;
use forge_kit::interrupt::Flag;
use forge_kit::{Console, Exit, Machine, find_in_path};

use crate::app::ports::Ports;
use crate::app::steps;
use crate::domain::options::{Parsed, USAGE, parse};
use crate::error::Error;

pub const SUBCOMMAND: &str = "init";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Environment {
    pub upstream: String,
    pub runtime_dir: Option<PathBuf>,
    pub temp_dir: PathBuf,
    pub language: String,
    pub nix_on_path: bool,
    pub unique: String,
}

impl Environment {
    #[must_use]
    pub fn current() -> Self {
        let variable = |name| {
            env::var(name)
                .ok()
                .filter(|value: &String| !value.is_empty())
        };
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        Self {
            upstream: variable("UPSTREAM").unwrap_or_else(|| UPSTREAM_REPOSITORY.to_owned()),
            runtime_dir: variable("XDG_RUNTIME_DIR").map(PathBuf::from),
            temp_dir: env::temp_dir(),
            language: variable("LC_ALL")
                .or_else(|| variable("LANG"))
                .unwrap_or_default(),
            nix_on_path: find_in_path("nix", &env::var("PATH").unwrap_or_default()).is_some(),
            unique: format!("{}-{nanos}", process::id()),
        }
    }
}

pub fn run(args: &[OsString], machine: &Machine) -> Result<Exit, Error> {
    let flags = match parse(args)? {
        Parsed::Run(flags) => flags,
        Parsed::Help => {
            print!("{USAGE}");
            return Ok(Exit::Success);
        }
    };

    let interrupt = Flag::register().map_err(Error::Signals)?;
    let mut terminal = Console::stdio(Some(interrupt.clone()));
    let mut stdout = io::stdout();
    let mut stderr = io::stderr();
    let enter = |top: &Path| {
        env::set_current_dir(top)?;
        env::current_dir()
    };
    let mut ports = Ports {
        commands: machine,
        files: machine,
        storage: machine,
        terminal: &mut terminal,
        interrupt: &interrupt,
        enter: &enter,
        out: &mut stdout,
        err: &mut stderr,
    };
    steps::init(&flags, &Environment::current(), &mut ports)
}
