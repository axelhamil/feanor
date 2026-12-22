#![expect(clippy::disallowed_methods)]

use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use forge_enroll::{self as enroll, Config, Error, Method, TpmDevice, fido2, tpm2};
use forge_kit::interrupt::Flag;
use forge_kit::{Exit, Machine, load_settings};

use super::finish;
use crate::Enrollment;

pub(crate) fn enroll_command(enrollment: &Enrollment) -> ExitCode {
    let method = match enrollment {
        Enrollment::Tpm2 => Method::Tpm2,
        Enrollment::Fido2 { device } => Method::Fido2 {
            device: device.as_deref(),
        },
    };
    finish(&format!("forge enroll {}", method.name()), run(method))
}

fn run(method: Method) -> Result<Exit, Error> {
    let machine = Machine::new(None);
    let path = env::var_os(enroll::CONFIG_VARIABLE).map(PathBuf::from);
    let config = enroll::config_for(method, load_settings(&machine, path.as_deref()))?;

    match method {
        Method::Tpm2 => enroll_tpm2(&config, &machine),
        Method::Fido2 { device } => Ok(fido2::run(
            device,
            config.luks_device.as_deref(),
            &machine,
            &mut io::stdout().lock(),
            &mut io::stderr().lock(),
        )),
    }
}

fn enroll_tpm2(config: &Config, machine: &Machine) -> Result<Exit, Error> {
    let runtime_dir = env::var_os(enroll::RUNTIME_DIRECTORY_VARIABLE).map(PathBuf::from);
    let settings = tpm2::Settings::resolve(config, runtime_dir.as_deref())?;
    let interrupt = Flag::register().map_err(Error::Signals)?;
    let ports = tpm2::Ports {
        commands: machine,
        files: machine,
        host: &TpmDevice { storage: machine },
        interrupt: &interrupt,
    };
    tpm2::run(
        &settings,
        &ports,
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    )
}
