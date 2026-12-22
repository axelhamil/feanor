#![expect(clippy::print_stderr)]

mod commands;

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::builder::NonEmptyStringValueParser;
use clap::{Parser, Subcommand};
use forge_ci::{
    badges, boot_time, build, closure_diff, drv_unchanged, flaky, mirror, pin_kernels, plan,
    promote, report, reproducibility,
};
use forge_kit::interrupt::Flag;
use forge_kit::{Coded, Exit, Machine, Revision};

#[derive(Parser)]
#[command(
    name = "forge-ci",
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
}

fn main() -> ExitCode {
    let command = Cli::parse().command;
    let stop = Flag::register()
        .inspect_err(|error| eprintln!("forge-ci: cannot watch for signals: {error}"))
        .ok();
    let machine = Machine::new(stop);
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
    }
}

fn finish(done: Result<Exit, impl Coded>) -> ExitCode {
    done.unwrap_or_else(|error| {
        eprintln!("{error}");
        error.exit()
    })
    .into()
}
