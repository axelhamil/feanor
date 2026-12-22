#![expect(clippy::print_stderr, clippy::print_stdout)]

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use forge_kit::interrupt::Flag;
use forge_kit::os::mount::TempMounts;
use forge_kit::{Machine, load_settings};

use crate::app::{beside_windows, sync};
use crate::settings::{
    BESIDE_WINDOWS_VARIABLE, BesideWindowsSettings, SYNC_VARIABLE, SyncSettings,
};

pub type ConfigPaths<'a> = &'a dyn Fn(&str) -> Option<PathBuf>;

pub const SUBCOMMAND: &str = "dual-boot";

const USAGE_ERROR: u8 = 2;

const USAGE: &str = "Usage: forge dual-boot sync
       forge dual-boot install-beside-windows DISK SYSTEM

  sync                    copy the Windows boot manager of another disk onto this ESP and put NixOS then Windows first in the firmware boot order
  install-beside-windows  make room for SYSTEM beside Windows on DISK
";

#[must_use]
pub fn run(args: &[OsString], config_paths: ConfigPaths) -> u8 {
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
        ["sync"] => sync_command(config_paths(SYNC_VARIABLE).as_deref()),
        ["install-beside-windows", disk, system] => beside_windows_command(
            disk,
            system,
            config_paths(BESIDE_WINDOWS_VARIABLE).as_deref(),
        ),
        ["install-beside-windows", ..] => {
            let esp_label = load_settings::<BesideWindowsSettings>(
                config_paths(BESIDE_WINDOWS_VARIABLE).as_deref(),
            )
            .ok()
            .map(|settings| beside_windows::Labels::of(&settings).esp);
            eprint!("{}", beside_windows::usage(esp_label.as_deref()));
            USAGE_ERROR
        }
        ["-h" | "--help"] => {
            print!("{USAGE}");
            0
        }
        _ => {
            eprint!("{USAGE}");
            USAGE_ERROR
        }
    }
}

fn sync_command(config_path: Option<&Path>) -> u8 {
    let settings: SyncSettings = match load_settings(config_path) {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("forge dual-boot: {error}");
            return 0;
        }
    };
    let mounts = TempMounts::new(&Machine);
    let mut stderr = io::stderr();
    let mut ports = sync::Ports {
        commands: &Machine,
        files: &Machine,
        storage: &Machine,
        mounts: &mounts,
        out: &mut stderr,
    };
    sync::sync(&settings, &mut ports);
    0
}

fn beside_windows_command(disk: &str, system: &str, config_path: Option<&Path>) -> u8 {
    let settings: BesideWindowsSettings = match load_settings(config_path) {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("forge dual-boot: {error}");
            return 1;
        }
    };
    let interrupt = match Flag::register() {
        Ok(flag) => flag,
        Err(error) => {
            eprintln!("forge dual-boot: cannot watch for interrupts: {error}");
            return 1;
        }
    };
    let mounts = TempMounts::new(&Machine);
    let mut stderr = io::stderr();
    let mut ports = beside_windows::Ports {
        commands: &Machine,
        files: &Machine,
        storage: &Machine,
        mounts: &mounts,
        sizes: &Machine,
        interrupt: &interrupt,
        out: &mut stderr,
    };
    beside_windows::install(&settings, disk, system, &mut ports)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ran(args: &[&str]) -> u8 {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        run(&args, &|_| None)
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

        let code = run(&args, &|variable| {
            asked.borrow_mut().push(variable.to_owned());
            None
        });

        assert_eq!(code, 1);
        assert_eq!(*asked.borrow(), ["FORGE_BESIDE_WINDOWS_CONFIG"]);
    }
}
