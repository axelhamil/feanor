#![expect(clippy::disallowed_methods, clippy::print_stderr)]

use std::env;
use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;

use forge_doctor::{self as doctor, Config, ForkDoctors, ForkReport, HostProbe, Options, System};
use forge_kit::Machine;
use forge_plugins::{DoctorForks, DoctorRun, FORK_TIMEOUT};

use crate::builtins;

struct PluginDoctors(DoctorForks);

impl ForkDoctors for PluginDoctors {
    fn doctor_lines(
        &self,
        root: bool,
        report: &mut dyn FnMut(ForkReport) -> io::Result<()>,
    ) -> io::Result<()> {
        self.0.run(root, &mut |run: DoctorRun| {
            report(ForkReport {
                name: run.name,
                lines: run.lines,
                problem: run.problem,
            })
        })
    }
}

pub fn doctor_command(dirs: &[PathBuf], all: bool, history: bool) -> ExitCode {
    let path = env::var_os(doctor::CONFIG_VARIABLE)
        .map_or_else(|| PathBuf::from(doctor::CONFIG_FILE), PathBuf::from);
    let config = match Config::load(&path) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("forge doctor: {error}");
            return ExitCode::FAILURE;
        }
    };

    let machine = Machine;
    let forks = PluginDoctors(DoctorForks {
        dirs: dirs.to_vec(),
        builtins: builtins(),
        timeout: FORK_TIMEOUT,
    });
    let system = System {
        commands: &machine,
        files: &machine,
        host: &HostProbe,
        clock: &machine,
        root: PathBuf::from("/"),
        forks: &forks,
    };
    let mut out = io::stdout().lock();

    if history {
        return match doctor::history(&config, &system, &mut out) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("forge doctor: cannot write the history: {error}");
                ExitCode::FAILURE
            }
        };
    }

    let options = Options {
        all,
        colors: io::stdout().is_terminal(),
    };
    match doctor::run(&config, &system, options, &mut out) {
        Ok(totals) if totals.failures > 0 => ExitCode::FAILURE,
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("forge doctor: cannot write the report: {error}");
            ExitCode::FAILURE
        }
    }
}
