#![expect(clippy::disallowed_methods, clippy::print_stderr, clippy::print_stdout)]

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use feanor_dual_boot::{
    BESIDE_WINDOWS_VARIABLE, BesideWindowsError, BesideWindowsSettings, Error, SYNC_VARIABLE,
    SyncError, SyncSettings, beside_windows, sync,
};
use feanor_kit::interrupt::Flag;
use feanor_kit::{Console, Exit, Machine, TempMounts, load_settings};

use super::finish;

type ConfigPaths<'a> = &'a dyn Fn(&str) -> Option<PathBuf>;

const USAGE: &str = "Usage: feanor dual-boot sync
       feanor dual-boot install-beside-windows DISK SYSTEM

  sync                    copy the Windows boot manager of another disk onto this ESP and put NixOS then Windows first in the firmware boot order
  install-beside-windows  make room for SYSTEM beside Windows on DISK
";

pub(crate) fn dual_boot_command(args: &[OsString]) -> ExitCode {
    let config_paths = |variable: &str| env::var_os(variable).map(PathBuf::from);
    finish(
        "feanor dual-boot",
        run(args, &config_paths, &Machine::new(None)),
    )
}

fn run(args: &[OsString], config_paths: ConfigPaths, machine: &Machine) -> Result<Exit, Error> {
    let words: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match words
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["sync"] => sync_command(config_paths(SYNC_VARIABLE).as_deref(), machine),
        ["install-beside-windows", disk, system] => beside_windows_command(
            disk,
            system,
            config_paths(BESIDE_WINDOWS_VARIABLE).as_deref(),
            machine,
        ),
        ["install-beside-windows", ..] => {
            let esp_label = load_settings::<BesideWindowsSettings>(
                machine,
                config_paths(BESIDE_WINDOWS_VARIABLE).as_deref(),
            )
            .ok()
            .map(|settings| beside_windows::Labels::of(&settings).esp);
            eprint!("{}", beside_windows::usage(esp_label.as_deref()));
            Ok(Exit::Usage)
        }
        ["-h" | "--help"] => {
            print!("{USAGE}");
            Ok(Exit::Success)
        }
        _ => {
            eprint!("{USAGE}");
            Ok(Exit::Usage)
        }
    }
}

fn sync_command(config_path: Option<&Path>, machine: &Machine) -> Result<Exit, Error> {
    let settings: SyncSettings = load_settings(machine, config_path).map_err(SyncError::from)?;
    let mounts = TempMounts::new(machine);
    let mut terminal = Console::stdio(None);
    let mut ports = sync::Ports {
        commands: machine,
        files: machine,
        storage: machine,
        mounts: &mounts,
        terminal: &mut terminal,
    };
    sync::sync(&settings, &mut ports)?;
    Ok(Exit::Success)
}

fn beside_windows_command(
    disk: &str,
    system: &str,
    config_path: Option<&Path>,
    machine: &Machine,
) -> Result<Exit, Error> {
    let settings: BesideWindowsSettings =
        load_settings(machine, config_path).map_err(BesideWindowsError::from)?;
    let interrupt = Flag::register().map_err(BesideWindowsError::Signals)?;
    let mounts = TempMounts::new(machine);
    let mut terminal = Console::stdio(Some(interrupt));
    let mut ports = beside_windows::Ports {
        commands: machine,
        files: machine,
        storage: machine,
        mounts: &mounts,
        sizes: machine,
        terminal: &mut terminal,
    };
    Ok(beside_windows::install(
        &settings, disk, system, &mut ports,
    )?)
}

#[cfg(test)]
mod tests {
    use feanor_kit::Coded;

    use super::*;

    fn exit_code(args: &[OsString], config_paths: ConfigPaths) -> u8 {
        run(args, config_paths, &Machine::new(None))
            .unwrap_or_else(|error| error.exit())
            .code()
    }

    fn ran(args: &[&str]) -> u8 {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        exit_code(&args, &|_| None)
    }

    #[test]
    fn sync_exits_0_even_without_its_config() {
        assert_eq!(ran(&["sync"]), 0);
    }

    #[test]
    fn an_unknown_or_missing_subcommand_is_a_usage_error() {
        assert_eq!(ran(&[]), 2);
        assert_eq!(ran(&["resync"]), 2);
        assert_eq!(ran(&["sync", "--now"]), 2);
        assert_eq!(ran(&["--help"]), 0);
    }

    #[test]
    fn install_beside_windows_without_its_two_arguments_is_a_usage_error() {
        assert_eq!(ran(&["install-beside-windows", "/dev/vdb"]), 2);
        assert_eq!(
            ran(&[
                "install-beside-windows",
                "/dev/vdb",
                "/nix/store/system",
                "x"
            ]),
            2
        );
    }

    #[test]
    fn install_beside_windows_reads_its_own_variable() {
        let asked = std::cell::RefCell::new(Vec::new());
        let args: Vec<OsString> = ["install-beside-windows", "/dev/vdb", "/nix/store/system"]
            .iter()
            .map(OsString::from)
            .collect();

        let code = exit_code(&args, &|variable| {
            asked.borrow_mut().push(variable.to_owned());
            None
        });

        assert_eq!(code, 1);
        assert_eq!(*asked.borrow(), ["FEANOR_BESIDE_WINDOWS_CONFIG"]);
    }
}
