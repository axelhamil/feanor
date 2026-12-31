use std::error::Error;
use std::io::Write;
use std::process::ExitCode;

use crate::interrupt;

const FAILURE: u8 = 1;
const USAGE: u8 = 2;
const USAGE_SUFFIX: &str = "_USAGE";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Success,
    Failure,
    Usage,
    Signal(i32),
    Child(u8),
    Stated(u8),
}

impl Exit {
    #[must_use]
    pub fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Failure => FAILURE,
            Self::Usage => USAGE,
            Self::Signal(signal) => interrupt::exit_code(signal),
            Self::Child(code) | Self::Stated(code) => code,
        }
    }

    #[must_use]
    pub fn of_code(code: &str) -> Self {
        if code.ends_with(USAGE_SUFFIX) {
            return Self::Usage;
        }
        Self::Failure
    }
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> Self {
        Self::from(exit.code())
    }
}

pub trait Coded: Error {
    fn code(&self) -> &'static str;

    fn exit(&self) -> Exit {
        Exit::of_code(self.code())
    }
}

pub fn report(prefix: &str, error: &dyn Coded, err: &mut dyn Write) -> Exit {
    let _ = writeln!(err, "{prefix}: {error}");
    error.exit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interrupt::{Interrupted, SIGINT, SIGTERM};
    use crate::process::run_error::RunError;

    #[test]
    fn the_suffix_table_maps_usage_to_2_and_the_rest_to_1() {
        assert_eq!(Exit::of_code("DUAL_BOOT_ARGS_USAGE").code(), 2);
        for code in [
            "INSTALL_DISK_INVALID",
            "PLUGIN_NOT_FOUND",
            "INSTALL_DISK_REFUSED",
            "COMMAND_TIMEOUT_UNAVAILABLE",
            "DOCTOR_CONFIG_INVALID",
            "UPSTREAM_PUSH_PROVIDER_FAILURE",
        ] {
            assert_eq!(Exit::of_code(code).code(), 1, "{code}");
        }
        assert_eq!(Exit::Success.code(), 0);
    }

    #[test]
    fn interrupted_exits_128_plus_the_signal() {
        assert_eq!(Interrupted(SIGINT).exit().code(), 130);
        assert_eq!(Interrupted(SIGTERM).exit().code(), 143);
    }

    #[test]
    fn a_child_failure_forwards_its_code() {
        assert_eq!(Exit::Child(4).code(), 4);
    }

    #[test]
    fn a_reported_error_is_one_line_after_its_prefix() {
        let mut err = Vec::new();

        let exit = report("feanor update", &RunError::TimedOut, &mut err);

        assert_eq!(exit, Exit::Failure);
        assert_eq!(err, b"feanor update: timed out\n");
    }
}
