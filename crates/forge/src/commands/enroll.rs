#![expect(clippy::disallowed_methods)]

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use forge_enroll as enroll;
use forge_kit::Machine;

use super::finish;
use crate::Enrollment;

pub fn enroll_command(method: &Enrollment) -> ExitCode {
    let method = match method {
        Enrollment::Tpm2 => enroll::Method::Tpm2,
        Enrollment::Fido2 { device } => enroll::Method::Fido2 {
            device: device.as_deref(),
        },
    };
    let path = env::var_os(enroll::CONFIG_VARIABLE).map(PathBuf::from);
    let runtime_dir = env::var_os(enroll::RUNTIME_DIRECTORY_VARIABLE).map(PathBuf::from);
    finish(
        &format!("forge enroll {}", method.name()),
        enroll::run(
            method,
            path.as_deref(),
            runtime_dir.as_deref(),
            &Machine::new(None),
        ),
    )
}
