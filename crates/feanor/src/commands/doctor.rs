#![expect(clippy::disallowed_methods)]

use std::env;
use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;

use feanor_doctor::{
    self as doctor, Config, Error, ForkDoctors, ForkReport, HostProbe, Options, System,
};
use feanor_kit::{Exit, Machine, load_settings};
use feanor_plugins::{DoctorForks, DoctorRun, FORK_TIMEOUT};

use super::finish;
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
                problem: run.problem.map(|problem| problem.to_string()),
            })
        })
    }
}

pub(crate) fn doctor_command(dirs: &[PathBuf], all: bool, history: bool) -> ExitCode {
    finish("feanor doctor", run(dirs, all, history))
}

fn run(dirs: &[PathBuf], all: bool, history: bool) -> Result<Exit, Error> {
    let path = env::var_os(doctor::CONFIG_VARIABLE)
        .map_or_else(|| PathBuf::from(doctor::CONFIG_FILE), PathBuf::from);
    let machine = Machine::new(None);
    let config: Config = load_settings(&machine, Some(&path))?;
    let forks = PluginDoctors(DoctorForks {
        dirs: dirs.to_vec(),
        builtins: builtins(),
        timeout: FORK_TIMEOUT,
    });
    let system = System {
        commands: &machine,
        files: &machine,
        host: &HostProbe {
            sudo_user: env::var("SUDO_USER").ok().filter(|user| !user.is_empty()),
        },
        clock: &machine,
        root: PathBuf::from("/"),
        forks: &forks,
    };
    let mut out = io::stdout().lock();

    if history {
        doctor::history(&config, &system, &mut out)?;
        return Ok(Exit::Success);
    }

    let options = Options {
        all,
        colors: io::stdout().is_terminal(),
    };
    let totals = doctor::run(&config, &system, options, &mut out)?;
    if totals.failures > 0 {
        return Ok(Exit::Failure);
    }
    Ok(Exit::Success)
}
