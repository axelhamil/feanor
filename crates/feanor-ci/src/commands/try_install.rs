use std::env;
use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;

use feanor_ci::try_install::{self, Environment, Error, Request};
use feanor_kit::interrupt::Flag;
use feanor_kit::{Exit, Machine};

const NAME: &str = "try-install";

pub(crate) fn refuse_devices() -> Result<(), Error> {
    let words: Vec<OsString> = env::args_os().skip(1).collect();
    match words.as_slice() {
        [name, words @ ..] if name == NAME => try_install::refuse_devices(words),
        _ => Ok(()),
    }
}

pub(crate) fn run(
    request: &Request,
    builder: &Machine,
    stop: Option<Flag>,
    out: &mut dyn Write,
) -> Result<Exit, Error> {
    let Some(interrupt) = stop else {
        return Ok(Exit::Failure);
    };
    let runner = Machine::new(None);
    let ports = try_install::Ports {
        builder,
        runner: &runner,
        interrupt: &interrupt,
    };
    try_install::run(request, &environment(), &ports, out)
}

fn environment() -> Environment {
    Environment {
        installer_hosts: super::text("INSTALLER_HOSTS"),
        kvm: path("KVM_DEVICE").unwrap_or_else(|| PathBuf::from("/dev/kvm")),
        firmware: path("FIRMWARE").unwrap_or_default(),
        firmware_variables: path("FIRMWARE_VARS").unwrap_or_default(),
        state_home: path("XDG_STATE_HOME")
            .or_else(|| path("HOME").map(|home| home.join(".local/state"))),
        runtime_dir: path("XDG_RUNTIME_DIR").unwrap_or_else(|| PathBuf::from("/tmp")),
    }
}

fn path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}
