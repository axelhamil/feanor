#![expect(clippy::print_stderr)]

mod commands;

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::builder::NonEmptyStringValueParser;
use clap::{Parser, Subcommand};
use feanor_ci::{
    badges, boot_time, build, closure_diff, drv_unchanged, flaky, mirror, pin_kernels, plan,
    pr_policy, promote, report, reproducibility, try_install, vm_launchers,
};
use feanor_kit::interrupt::Flag;
use feanor_kit::{Coded, Exit, Machine, Revision};

const TRY_INSTALL: &str = "Boots the guided ISO in a local QEMU window, or with <HOST> the installer ISO of that host, as on a
new machine: UEFI firmware with Secure Boot in setup mode, a software TPM2 and a blank disk image.
Run it from your fork: it builds .#installer or .#installer-<HOST> first. The disk image, the
firmware variables and the TPM state live in $XDG_STATE_HOME/try-install/<HOST>/, or guided-installer/
without a host, so running it again boots the installed system.

It never touches a real disk: to install on a machine, boot the ISO on it (docs/tutorials/install.md).";

#[derive(Parser)]
#[command(
    name = "feanor-ci",
    about = "The CI of a Fëanor flake: each subcommand is one step of its workflows",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(
        about = "Plan the CI run: the checks to build, the ones skipped and why, as GITHUB_OUTPUT lines",
        disable_help_flag = true
    )]
    Plan {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, help = "EVENT")]
        args: Vec<OsString>,
    },
    #[command(
        about = "Build one check and write its result, excerpt and evidence",
        disable_help_flag = true
    )]
    Build {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "SYSTEM CHECK OUT-DIR [--base-input INPUT --base FLAKE-REF]"
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Write the report of a CI run from its results, for the run summary or a comment",
        disable_help_flag = true
    )]
    Report {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "[--comment]"
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Move the deploy branch of every host whose checks passed",
        disable_help_flag = true
    )]
    Promote {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "RESULTS-DIR SHA"
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Write, publish or read the badges of the badges branch",
        disable_help_flag = true
    )]
    Badges {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "checks OUT-DIR, reproducibility SUMMARY OUT-DIR, publish DIR or read FILE"
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Build every system twice and compare the builds",
        disable_help_flag = true
    )]
    Reproducibility {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "[HOST]..."
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Compare the toplevel derivation of every host with a base revision",
        name = "drv-unchanged",
        disable_help_flag = true
    )]
    DrvUnchanged {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "BASE [--commits RANGE]"
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Run one VM check several times and record each run",
        disable_help_flag = true
    )]
    Flaky {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "SYSTEM CHECK RUNS OUT-DIR"
        )]
        args: Vec<OsString>,
    },
    #[command(
        about = "Plan the VM checks whose flakiness this tree has not measured yet",
        name = "flaky-plan",
        disable_help_flag = true
    )]
    FlakyPlan {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<OsString>,
    },
    #[command(
        about = "Write the flaky report and the history of the runs",
        name = "flaky-report",
        disable_help_flag = true
    )]
    FlakyReport {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            help = "RESULTS-DIR HISTORY-OUT-DIR"
        )]
        args: Vec<OsString>,
    },
    #[command(about = "Read the boot times the binary cache holds, without building")]
    BootTime {
        #[arg(help = "The flake whose boot tests are read")]
        flake_ref: String,
        #[arg(help = "Where boot-time.json is written")]
        out_dir: PathBuf,
    },
    #[command(about = "Compare the packages of every host with a base revision")]
    ClosureDiff {
        #[arg(help = "The revision or branch to compare with")]
        base: Revision,
        #[arg(long, help = "Only say why nothing was built, as BUILD=false does")]
        no_build: bool,
    },
    #[command(about = "Push main and the deploy branches to a mirror")]
    Mirror {
        #[arg(
            help = "The git URL of the mirror",
            value_parser = NonEmptyStringValueParser::new()
        )]
        url: String,
    },
    #[command(about = "Pin the host kernels a Cachix cache holds, so it never evicts them")]
    PinKernels {
        #[arg(
            help = "The name of the Cachix cache",
            value_parser = NonEmptyStringValueParser::new()
        )]
        cache: String,
    },
    #[command(about = "Require a triaged issue behind every pull request")]
    PrPolicy {
        #[command(subcommand)]
        step: PrPolicyStep,
    },
    #[command(
        about = "Install a host from its installer ISO in a local QEMU window",
        long_about = TRY_INSTALL,
        override_usage = "nix run .#try-install -- [HOST] [--disk-size SIZE] [--reset]"
    )]
    TryInstall {
        #[arg(help = "A host with the disk feature; without one, the guided ISO asks everything")]
        host: Option<String>,
        #[arg(
            long,
            value_name = "SIZE",
            default_value = "32G",
            help = "Size of the disk image when it is created"
        )]
        disk_size: try_install::DiskSize,
        #[arg(
            long,
            help = "Erase the disk, the firmware variables and the TPM, then start again"
        )]
        reset: bool,
    },
    #[command(about = "Name the test scripts that start a VM without machine_command")]
    CheckVmLaunchers {
        #[arg(help = "The folder of the flake, whose hosts, lib, modules and tooling are read")]
        flake_dir: PathBuf,
        #[arg(
            value_name = "RUN_SCRIPT",
            help = "A script, relative to that folder, that may start a NixOS run script"
        )]
        run_scripts: Vec<String>,
    },
}

#[derive(Subcommand)]
enum PrPolicyStep {
    #[command(about = "Say what a pull request and its issue still need, and fail if anything")]
    Check {
        #[arg(help = "The number of the pull request")]
        pull_request: u64,
    },
    #[command(about = "Run the policy again on the open pull requests that close an issue")]
    Rerun {
        #[arg(help = "The number of the issue")]
        issue: u64,
    },
    #[command(about = "Close the issues of the pull request a commit merged")]
    Close {
        #[arg(help = "The commit pushed by the merge")]
        sha: String,
    },
}

fn main() -> ExitCode {
    if let Err(refusal) = commands::try_install::refuse_devices() {
        return finish(Err(refusal));
    }

    let command = Cli::parse().command;
    let stop = Flag::register()
        .inspect_err(|error| eprintln!("feanor-ci: cannot watch for signals: {error}"))
        .ok();
    let machine = Machine::new(stop.clone());
    let out = &mut io::stdout();
    let err = &mut io::stderr();
    match command {
        Command::Plan { args } => finish(plan::run(
            &args,
            commands::plan_summary().as_deref(),
            &machine,
            out,
        )),
        Command::Build { args } => finish(build::run(
            &args,
            &commands::build_environment(),
            &machine,
            out,
            err,
        )),
        Command::Report { args } => {
            finish(report::run(&args, &commands::report_environment(), out))
        }
        Command::Promote { args } => finish(promote::run(
            &args,
            &commands::promote_environment(),
            &machine,
            out,
            err,
        )),
        Command::Badges { args } => finish(badges::run(
            &args,
            &commands::badges_environment(),
            &machine,
            out,
            err,
        )),
        Command::Reproducibility { args } => {
            finish(reproducibility::run(&args, &machine, out, err))
        }
        Command::DrvUnchanged { args } => finish(drv_unchanged::run(
            &args,
            commands::pull_request_title().as_deref(),
            &machine,
            out,
        )),
        Command::Flaky { args } => finish(flaky::run::run(&args, &machine, out, err)),
        Command::FlakyPlan { args } => finish(flaky::plan::run(&args, &machine, out, err)),
        Command::FlakyReport { args } => finish(flaky::report::run(
            &args,
            &commands::flaky_report_environment(),
            &machine,
            out,
            err,
        )),
        Command::BootTime { flake_ref, out_dir } => {
            finish(boot_time::run(&flake_ref, &out_dir, &machine, out, err))
        }
        Command::ClosureDiff { base, no_build } => finish(closure_diff::run(
            &base,
            no_build,
            &commands::closure_diff_environment(),
            &machine,
            out,
        )),
        Command::Mirror { url } => {
            finish(mirror::run(&url, &commands::mirror_environment(), &machine))
        }
        Command::PinKernels { cache } => finish(pin_kernels::run(
            &cache,
            &commands::pin_kernels_environment(),
            &machine,
            out,
            err,
        )),
        Command::PrPolicy { step } => finish(pr_policy_step(step, &machine, out, err)),
        Command::TryInstall {
            host,
            disk_size,
            reset,
        } => {
            let request = try_install::Request {
                host,
                disk_size,
                reset,
            };
            finish(commands::try_install::run(&request, &machine, stop, out))
        }
        Command::CheckVmLaunchers {
            flake_dir,
            run_scripts,
        } => finish(vm_launchers::run(&flake_dir, &run_scripts, err)),
    }
}

fn pr_policy_step(
    step: PrPolicyStep,
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, pr_policy::Error> {
    match step {
        PrPolicyStep::Check { pull_request } => pr_policy::check(pull_request, machine, out),
        PrPolicyStep::Rerun { issue } => pr_policy::rerun(issue, machine, out, err),
        PrPolicyStep::Close { sha } => pr_policy::close(&sha, machine, out),
    }
}

fn finish(done: Result<Exit, impl Coded>) -> ExitCode {
    done.unwrap_or_else(|error| {
        eprintln!("{error}");
        error.exit()
    })
    .into()
}
