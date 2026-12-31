#![expect(clippy::disallowed_methods, clippy::print_stderr)]

use std::env;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, ExitStatus};
use std::time::Duration;

use super::Machine;
use super::executable::find_in_path;
use crate::interrupt::{self, Flag};
use crate::invocation::{Invocation, Output};
use crate::ports::commands::{Answer, Commands};
use crate::process::run_error::RunError;
use crate::process::{self, Limits, OUTPUT_LIMIT, Stderr, Stopping};

const COMMAND_TIMEOUT: Duration = Duration::from_secs(60);

impl Commands for Machine {
    fn run(&self, invocation: &Invocation) -> Result<Answer, RunError> {
        let answer = answer(invocation, &self.stopping);
        explain(invocation, &answer);
        self.stopping.die_if_stopping();
        answer
    }
}

impl Machine {
    pub fn attach_until_stopped(
        &self,
        invocation: &Invocation,
        interrupt: &Flag,
    ) -> Result<Answer, RunError> {
        let answer = process::status_until_stopped(&mut command(invocation), interrupt)
            .map(exited)
            .map_err(|source| RunError::Spawn {
                program: invocation.program.clone(),
                source,
            });
        explain(&invocation.clone().attached(), &answer);
        answer
    }
}

fn explain(invocation: &Invocation, ran: &Result<Answer, RunError>) {
    if let Some(reason) = reason(invocation, ran) {
        eprintln!("{reason}");
    }
}

fn reason(invocation: &Invocation, ran: &Result<Answer, RunError>) -> Option<String> {
    let program = &invocation.program;
    let on_terminal = matches!(invocation.output, Output::Shown | Output::Attached);
    match ran {
        Ok(answer) if on_terminal && !interrupt::stop_requested() => answer.death_of(program),
        Err(error @ RunError::Spawn { .. }) if invocation.output == Output::Shown => {
            Some(error.to_string())
        }
        Err(error) if invocation.output == Output::Shown => Some(format!("{program}: {error}")),
        _ => None,
    }
}

fn answer(invocation: &Invocation, stopping: &Stopping) -> Result<Answer, RunError> {
    let mut command = command(invocation);
    let timeout = invocation.timeout.unwrap_or(COMMAND_TIMEOUT);
    let cannot_run = |source| RunError::Spawn {
        program: invocation.program.clone(),
        source,
    };

    let stderr = match invocation.output {
        Output::Attached => return command.status().map(exited).map_err(cannot_run),
        Output::Discarded => {
            return process::status_within(&mut command, timeout, stopping)
                .map_err(cannot_run)?
                .map(exited)
                .ok_or(RunError::TimedOut);
        }
        Output::Captured => Stderr::Kept,
        Output::Shown => Stderr::Shown,
    };

    let limits = Limits {
        timeout,
        output: invocation.output_limit.unwrap_or(OUTPUT_LIMIT),
    };
    let input = invocation.input.as_deref().map(Vec::as_slice);
    let captured = process::run_capped(&mut command, input, limits, stderr, stopping)
        .map_err(cannot_run)?
        .ok_or(RunError::TimedOut)?;
    if captured.overflowed {
        return Err(RunError::Overflowed {
            limit: limits.output,
        });
    }
    Ok(Answer {
        stdout: String::from_utf8_lossy(&captured.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&captured.stderr).into_owned(),
        ..exited(captured.status)
    })
}

fn exited(status: ExitStatus) -> Answer {
    Answer {
        code: status.code(),
        signal: status.signal(),
        ..Answer::default()
    }
}

pub(super) fn command(invocation: &Invocation) -> Command {
    let Some(owner) = invocation.run_as else {
        let mut command = Command::new(&invocation.program);
        command
            .args(&invocation.args)
            .args(&invocation.os_args)
            .envs(invocation.env.iter().map(|(name, value)| (name, value)));
        return command;
    };

    let search_path = env::var("PATH").unwrap_or_default();
    let env_program = find_in_path("env", &search_path)
        .map_or_else(|| "env".to_owned(), |path| path.display().to_string());
    let mut command = Command::new("setpriv");
    command
        .arg(format!("--reuid={}", owner.uid))
        .arg(format!("--regid={}", owner.gid))
        .args(["--init-groups", "--reset-env"])
        .arg(env_program)
        .arg(format!("PATH={search_path}"))
        .args(
            invocation
                .env
                .iter()
                .map(|(name, value)| format!("{name}={value}")),
        )
        .arg(&invocation.program)
        .args(&invocation.args)
        .args(&invocation.os_args);
    command
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Instant;

    use super::*;
    use crate::interrupt::SIGTERM;

    thread_local! {
        static DIED_OF: Cell<Option<i32>> = const { Cell::new(None) };
    }

    fn record(signal: i32) {
        DIED_OF.set(Some(signal));
    }

    #[test]
    fn a_raised_output_limit_keeps_an_output_the_default_one_refuses() {
        let long = Invocation::new("head", &["-c", "1100000", "/dev/zero"]);
        let machine = Machine::new(None);

        let refused = machine.run(&long).unwrap_err();
        let kept = machine
            .run(&long.clone().output_limit(2 * 1024 * 1024))
            .unwrap();

        assert_eq!(refused.to_string(), "printed more than 1048576 bytes");
        assert!(kept.succeeded());
        assert_eq!(kept.stdout.len(), 1_100_000);
    }

    #[test]
    fn a_command_that_cannot_start_or_runs_too_long_is_an_error_in_every_mode() {
        let machine = Machine::new(None);
        let missing = Invocation::new("/nowhere/tool", &[]);
        for invocation in [
            missing.clone(),
            missing.clone().attached(),
            missing.clone().discard_output(),
        ] {
            assert_eq!(
                machine.run(&invocation).unwrap_err().to_string(),
                "cannot run /nowhere/tool: No such file or directory (os error 2)"
            );
        }

        let slow = Invocation::new("sleep", &["30"]).timeout(Duration::from_millis(100));
        for invocation in [slow.clone(), slow.discard_output()] {
            assert!(matches!(machine.run(&invocation), Err(RunError::TimedOut)));
        }
    }

    #[test]
    fn a_loud_command_that_gives_no_answer_is_named_once() {
        let loud = Invocation::new("nix", &["build"]).loud();
        let spawn = RunError::Spawn {
            program: "nix".to_owned(),
            source: std::io::Error::from_raw_os_error(2),
        };

        assert_eq!(
            reason(&loud, &Err(spawn)).as_deref(),
            Some("cannot run nix: No such file or directory (os error 2)")
        );
        assert_eq!(
            reason(&loud, &Err(RunError::TimedOut)).as_deref(),
            Some("nix: timed out")
        );
        assert_eq!(reason(&loud.attached(), &Err(RunError::TimedOut)), None);
    }

    #[test]
    fn a_failed_command_is_an_answer_and_not_an_error() {
        let answer = Machine::new(None)
            .run(&Invocation::new("sh", &["-c", "echo why >&2; exit 3"]))
            .unwrap();

        assert!(!answer.succeeded());
        assert_eq!(answer.exit_code(), 3);
        assert_eq!(answer.stderr, "why\n");
    }

    #[test]
    fn a_stopping_machine_dies_with_the_signal_after_the_child() {
        DIED_OF.set(None);
        let machine = Machine::with_die(Some(Flag::raised_by(SIGTERM)), record);

        let answer = machine.run(&Invocation::new("true", &[]).attached());

        assert!(answer.unwrap().succeeded());
        assert_eq!(DIED_OF.get(), Some(SIGTERM));
    }

    #[test]
    fn a_stopping_machine_stops_a_running_child_before_it_dies() {
        DIED_OF.set(None);
        let started = Instant::now();
        let machine = Machine::with_die(Some(Flag::raised_by(SIGTERM)), record);

        let answer = machine.run(&Invocation::new("sleep", &["30"]));

        assert!(matches!(answer, Err(RunError::TimedOut)));
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(DIED_OF.get(), Some(SIGTERM));
    }

    #[test]
    fn an_attached_child_is_stopped_and_its_caller_goes_on() {
        let started = Instant::now();
        let sleep = Invocation::new("sleep", &["30"]);

        let answer = Machine::new(None).attach_until_stopped(&sleep, &Flag::raised_by(SIGTERM));

        assert!(!answer.unwrap().succeeded());
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_machine_without_a_flag_lets_its_child_finish() {
        DIED_OF.set(None);

        let answer = Machine::with_die(None, record).run(&Invocation::new("true", &[]));

        assert!(answer.unwrap().succeeded());
        assert_eq!(DIED_OF.get(), None);
    }
}
