#![expect(clippy::disallowed_methods)]

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use forge_enroll as enroll;

use crate::Enrollment;

pub fn enroll_command(method: &Enrollment) -> ExitCode {
    let method = match method {
        Enrollment::Tpm2 => enroll::Method::Tpm2,
        Enrollment::Fido2 { device } => enroll::Method::Fido2 {
            device: device.as_deref(),
        },
    };
    let path = env::var_os(enroll::CONFIG_VARIABLE).map(PathBuf::from);
    ExitCode::from(enroll::run(method, path.as_deref()))
}
