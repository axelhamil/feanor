#![expect(clippy::print_stderr, clippy::print_stdout)]

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use forge_kit::interrupt::{Flag, Interrupted};
use forge_kit::os::privilege;
use forge_kit::{Answer, Coded, Console, Exit, Machine, load_settings};

use crate::app::install::install;
use crate::app::ports::Ports;
use crate::error::Error;
use crate::settings::Config;

pub const SUBCOMMAND: &str = "install";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    pub disk: Option<String>,
    pub passphrase_file: Option<PathBuf>,
    pub password_files: Vec<(String, PathBuf)>,
    pub beside_windows: bool,
    pub yes: bool,
    pub reboot: bool,
}

impl Options {
    #[must_use]
    pub fn password_file(&self, user: &str) -> Option<&Path> {
        self.password_files
            .iter()
            .find(|(owner, _)| owner == user)
            .map(|(_, file)| file.as_path())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    Run(Options),
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("unknown argument {0}")]
    Unknown(String),
    #[error("{0}")]
    Missing(&'static str),
}

impl Coded for ParseError {
    fn code(&self) -> &'static str {
        match self {
            Self::Unknown(_) => "INSTALL_ARGS_USAGE",
            Self::Missing(_) => "INSTALL_ARGS_INVALID",
        }
    }
}

pub fn parse(args: &[OsString]) -> Result<Parsed, ParseError> {
    let mut options = Options {
        reboot: true,
        ..Options::default()
    };
    let mut args = args.iter().map(|arg| arg.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        let mut value = |missing| {
            args.next()
                .filter(|value| !value.is_empty())
                .ok_or(ParseError::Missing(missing))
        };
        match arg.as_str() {
            "--disk" => options.disk = Some(value("--disk needs a device")?),
            "--passphrase-file" => {
                options.passphrase_file =
                    Some(PathBuf::from(value("--passphrase-file needs a file")?));
            }
            "--password-file" => {
                let entry = value("--password-file needs USER=FILE")?;
                let (user, file) = entry.split_once('=').unwrap_or((&entry, &entry));
                let (user, file) = (user.to_owned(), PathBuf::from(file));
                options.password_files.retain(|(owner, _)| *owner != user);
                options.password_files.push((user, file));
            }
            "--beside-windows" => options.beside_windows = true,
            "--yes" => options.yes = true,
            "--no-reboot" => options.reboot = false,
            "-h" | "--help" => return Ok(Parsed::Help),
            _ => return Err(ParseError::Unknown(arg)),
        }
    }
    Ok(Parsed::Run(options))
}

#[must_use]
pub fn usage(host_name: &str) -> String {
    format!(
        "Usage: forge install [--disk DEVICE] [--beside-windows] [--passphrase-file FILE] [--password-file USER=FILE]... [--yes] [--no-reboot]

Installs {host_name} on a whole disk and erases everything on it, or beside Windows.
Every value not given on the command line is asked for, unless --yes is set.

  --disk DEVICE              disk to erase, such as /dev/nvme0n1
  --beside-windows           keep Windows on the disk: NixOS goes in its free space and shares its ESP (docs/how-to/dual-boot.md)
  --passphrase-file FILE     file holding the disk encryption passphrase
  --password-file USER=FILE  file holding the login password of USER
  --yes                      ask nothing: erase without confirmation, fail on a missing value, reboot at the end
  --no-reboot                stay on the installer once the install is done
"
    )
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Stop {
    #[error("{0}")]
    Refused(String),
    #[error("stopped with exit code {0}")]
    Quit(u8),
    #[error(transparent)]
    Interrupted(#[from] Interrupted),
}

impl Coded for Stop {
    fn code(&self) -> &'static str {
        match self {
            Self::Refused(_) => "INSTALL_REFUSED",
            Self::Quit(_) => "INSTALL_STEP_CHILD_FAILED",
            Self::Interrupted(interrupted) => interrupted.code(),
        }
    }

    fn exit(&self) -> Exit {
        match self {
            Self::Refused(_) => Exit::of_code(self.code()),
            Self::Quit(code) => Exit::Child(*code),
            Self::Interrupted(interrupted) => interrupted.exit(),
        }
    }
}

impl Stop {
    pub(crate) fn failed(answer: &Answer) -> Self {
        Self::Quit(answer.exit_code())
    }
}

pub fn run(
    args: &[OsString],
    config_path: Option<&Path>,
    machine: &Machine,
) -> Result<Exit, Error> {
    if !privilege::runs_as_root() {
        return Err(Error::Sudo(privilege::reexec_as_root(SUBCOMMAND, args)));
    }

    let config: Config = load_settings(config_path)?;
    let options = match parse(args) {
        Ok(Parsed::Run(options)) => options,
        Ok(Parsed::Help) => {
            print!("{}", usage(&config.host_name));
            return Ok(Exit::Success);
        }
        Err(error @ ParseError::Unknown(_)) => {
            eprint!("{}", usage(&config.host_name));
            return Ok(error.exit());
        }
        Err(error @ ParseError::Missing(_)) => return Err(error.into()),
    };

    let interrupt = Flag::register().map_err(Error::Signals)?;
    let mut terminal = Console::stdio(Some(interrupt.clone()));
    let mut stderr = io::stderr();
    let mut ports = Ports {
        commands: machine,
        files: machine,
        storage: machine,
        terminal: &mut terminal,
        interrupt: &interrupt,
        out: &mut stderr,
    };
    Ok(install(&config, &options, &mut ports))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Result<Parsed, ParseError> {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        parse(&args)
    }

    #[test]
    fn every_flag_is_read_and_reboot_is_the_default() {
        let Ok(Parsed::Run(options)) = parsed(&[
            "--disk",
            "/dev/vda",
            "--passphrase-file",
            "/tmp/pass",
            "--password-file",
            "alice=/tmp/alice",
            "--beside-windows",
            "--yes",
        ]) else {
            panic!("the flags were refused");
        };

        assert_eq!(options.disk.as_deref(), Some("/dev/vda"));
        assert_eq!(
            options.passphrase_file.as_deref(),
            Some(Path::new("/tmp/pass"))
        );
        assert_eq!(
            options.password_file("alice"),
            Some(Path::new("/tmp/alice"))
        );
        assert!(options.beside_windows && options.yes && options.reboot);
    }

    #[test]
    fn a_password_file_given_twice_for_a_user_keeps_the_last() {
        let Ok(Parsed::Run(options)) = parsed(&[
            "--password-file",
            "alice=/tmp/a",
            "--password-file",
            "alice=/tmp/b",
            "--no-reboot",
        ]) else {
            panic!("the flags were refused");
        };

        assert_eq!(options.password_files.len(), 1);
        assert_eq!(options.password_file("alice"), Some(Path::new("/tmp/b")));
        assert!(!options.reboot);
    }

    #[test]
    fn a_password_file_without_an_equal_sign_names_both_user_and_file_like_the_shell() {
        let Ok(Parsed::Run(options)) = parsed(&["--password-file", "alice"]) else {
            panic!("the flags were refused");
        };

        assert_eq!(options.password_file("alice"), Some(Path::new("alice")));
    }

    #[test]
    fn an_unknown_flag_is_a_usage_error_with_exit_code_2() {
        let error = parsed(&["--disk", "/dev/vda", "--force"]).unwrap_err();

        assert_eq!(error, ParseError::Unknown("--force".to_owned()));
        assert_eq!(error.exit().code(), 2);
    }

    #[test]
    fn a_flag_without_its_value_or_with_an_empty_one_exits_1_with_its_message() {
        assert_eq!(
            parsed(&["--disk"]).unwrap_err(),
            ParseError::Missing("--disk needs a device")
        );
        assert_eq!(
            parsed(&["--passphrase-file", ""]).unwrap_err(),
            ParseError::Missing("--passphrase-file needs a file")
        );
        assert_eq!(parsed(&["--password-file"]).unwrap_err().exit().code(), 1);
    }

    #[test]
    fn help_wins_over_the_flags_after_it_but_not_over_an_unknown_one_before() {
        assert_eq!(parsed(&["--yes", "-h", "--bogus"]), Ok(Parsed::Help));
        assert_eq!(
            parsed(&["--bogus", "--help"]),
            Err(ParseError::Unknown("--bogus".to_owned()))
        );
    }

    #[test]
    fn the_usage_names_the_host_and_the_forge_command() {
        let usage = usage("example");

        assert!(usage.starts_with("Usage: forge install [--disk DEVICE]"));
        assert!(usage.contains("Installs example on a whole disk"));
        assert!(usage.ends_with("once the install is done\n"));
    }

    #[test]
    fn an_interrupt_exits_130_and_a_stop_request_143() {
        assert_eq!(Stop::from(Interrupted(2)).exit().code(), 130);
        assert_eq!(Stop::from(Interrupted(15)).exit().code(), 143);
        assert_eq!(Stop::from(Interrupted(1)).exit().code(), 129);
    }

    #[test]
    fn a_failed_step_exits_with_its_own_code() {
        assert_eq!(Stop::failed(&Answer::exited(4)).exit().code(), 4);
        assert_eq!(Stop::failed(&Answer::failed("killed")).exit().code(), 1);
    }
}
