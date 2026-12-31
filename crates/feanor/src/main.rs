#![expect(clippy::disallowed_methods)]

mod commands;

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use feanor_plugins as plugins;
use feanor_update as update;

use commands::agent::agent_command;
use commands::auto_upgrade::auto_upgrade_command;
use commands::check_docs::check_docs_command;
use commands::doctor::doctor_command;
use commands::dual_boot::dual_boot_command;
use commands::enroll::enroll_command;
use commands::init::init_command;
use commands::install::install_command;
use commands::plugins::external_command;
use commands::setup::setup_command;
use commands::update::update_command;
use commands::upstream::upstream_command;

#[derive(Parser)]
#[command(
    name = "feanor",
    version,
    about = "The command line of a Fëanor flake: built-in commands, and the feanor-<name> commands a fork adds",
    allow_external_subcommands = true,
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(
        about = "Check the docs: links and anchors, the docs/README.md index, names a fork lacks, a section per module"
    )]
    CheckDocs {
        #[arg(default_value = ".", help = "Root of the flake")]
        root: PathBuf,
    },
    #[command(
        about = "Check this machine, one line per check: OK, WARN, FAIL or SKIP when it does not apply; run it with sudo for the checks that need root"
    )]
    Doctor {
        #[arg(
            long,
            conflicts_with = "history",
            help = "List every file on / that the next boot erases"
        )]
        all: bool,
        #[arg(long, help = "List the last 10 runs of auto-upgrade")]
        history: bool,
    },
    #[command(
        about = "Pull the version CI validated for this machine and apply it, as the auto-upgrade service does",
        name = "auto-upgrade"
    )]
    AutoUpgrade,
    #[command(
        about = "Pull the host's flake checkout, then run nh os switch with the given arguments",
        disable_help_flag = true
    )]
    Update {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "Arguments for nh os switch"
        )]
        args: Vec<OsString>,
    },
    #[command(about = "Enroll a TPM2 or a security key to unlock the LUKS disk of this host")]
    Enroll {
        #[command(subcommand)]
        method: Enrollment,
    },
    #[command(
        about = "Install this installer's host on a whole disk, or beside Windows, asking for every value not given",
        disable_help_flag = true
    )]
    Install {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "--disk DEVICE, --beside-windows, --passphrase-file FILE, --password-file USER=FILE, --yes, --no-reboot"
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Ask the questions of the guided ISO, write the machine repository and install the system from it",
        disable_help_flag = true
    )]
    Setup {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
        args: Vec<OsString>,
    },
    #[command(
        about = "Keep Windows in the boot menu and the firmware boot order, or make room for NixOS beside it",
        name = "dual-boot",
        disable_help_flag = true
    )]
    DualBoot {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "sync, or install-beside-windows DISK SYSTEM"
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Show what the starter changed, then merge its latest release into a branch of origin and open its pull request",
        disable_help_flag = true
    )]
    Upstream {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "--yes, and the starter: URL or OWNER/REPO"
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Make a fresh fork yours: write its host and person from the examples, then remove them",
        disable_help_flag = true
    )]
    Init {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "--host NAME, --login LOGIN, --yes and the other options of --help"
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Open an AI coding agent in this machine's repository, the default one unless named"
    )]
    Agent {
        #[arg(help = "Agent to open, one of --list")]
        name: Option<String>,
        #[arg(
            long,
            conflicts_with = "name",
            help = "List the installed agents and the default one"
        )]
        list: bool,
    },
    #[command(external_subcommand)]
    External(Vec<OsString>),
}

#[derive(Subcommand)]
enum Enrollment {
    #[command(
        about = "Enroll the TPM2 bound to Secure Boot, as the tpm2-enroll service does at boot"
    )]
    Tpm2,
    #[command(about = "Enroll a FIDO2 security key, the passphrase stays as a fallback")]
    Fido2 {
        #[arg(help = "LUKS device, the disk of this host by default")]
        device: Option<String>,
    },
}

fn main() -> ExitCode {
    let dirs = plugins::search_dirs(
        [plugins::COMMANDS_PATH_VARIABLE, "PATH"]
            .iter()
            .filter_map(env::var_os),
    );
    let mut command = Cli::command();
    if wants_overview() {
        command = command.after_help(plugins::overview(&dirs, &builtins()));
    }

    let cli = match Cli::from_arg_matches(&command.get_matches()) {
        Ok(cli) => cli,
        Err(error) => error.exit(),
    };

    match cli.command {
        Command::CheckDocs { root } => check_docs_command(&root),
        Command::Doctor { all, history } => doctor_command(&dirs, all, history),
        Command::AutoUpgrade => auto_upgrade_command(),
        Command::Update { .. } => update_command(&update::arguments(env::args_os())),
        Command::Enroll { method } => enroll_command(&method),
        Command::Install { .. } => install_command(&raw_arguments()),
        Command::Setup { .. } => setup_command(&raw_arguments()),
        Command::DualBoot { .. } => dual_boot_command(&raw_arguments()),
        Command::Upstream { .. } => upstream_command(&raw_arguments()),
        Command::Init { .. } => init_command(&raw_arguments()),
        Command::Agent { name, list } => agent_command(name.as_deref(), list),
        Command::External(args) => external_command(&dirs, &args),
    }
}

fn raw_arguments() -> Vec<OsString> {
    env::args_os().skip(2).collect()
}

fn builtins() -> Vec<String> {
    Cli::command()
        .get_subcommands()
        .map(|subcommand| subcommand.get_name().to_owned())
        .chain(["help".to_owned()])
        .collect()
}

fn wants_overview() -> bool {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => true,
        [only] => ["help", "--help", "-h"].iter().any(|flag| only == *flag),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_option_comes_before_the_subcommand_whose_raw_arguments_are_taken() {
        assert_eq!(Cli::command().get_arguments().count(), 0);
    }
}
