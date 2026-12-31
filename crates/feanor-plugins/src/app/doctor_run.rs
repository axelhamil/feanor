use std::io;
use std::path::PathBuf;
use std::time::Duration;

use feanor_contracts::plugin::DoctorLine;
use feanor_kit::process::Captured;

use crate::app::describe::{DESCRIBE_TIMEOUT, describe};
use crate::error::ForkProblem;
use crate::infra::ask::ask;
use crate::infra::find::{Plugin, list};

pub(crate) const DOCTOR_FLAG: &str = "--feanor-doctor";
pub(crate) const ROOT_VARIABLE: &str = "FEANOR_DOCTOR_ROOT";
pub const FORK_TIMEOUT: Duration = Duration::from_secs(30);

pub struct DoctorRun {
    pub name: String,
    pub lines: Vec<DoctorLine>,
    pub problem: Option<ForkProblem>,
}

pub struct DoctorForks {
    pub dirs: Vec<PathBuf>,
    pub builtins: Vec<String>,
    pub timeout: Duration,
}

impl DoctorForks {
    pub fn run(
        &self,
        root: bool,
        visit: &mut dyn FnMut(DoctorRun) -> io::Result<()>,
    ) -> io::Result<()> {
        for plugin in list(&self.dirs, &self.builtins) {
            let joins =
                describe(&plugin, DESCRIBE_TIMEOUT).is_ok_and(|description| description.doctor);
            if joins {
                visit(run(&plugin, root, self.timeout))?;
            }
        }
        Ok(())
    }
}

fn run(plugin: &Plugin, root: bool, timeout: Duration) -> DoctorRun {
    let name = format!("feanor-{}", plugin.name);
    let (lines, problem) = match captured(plugin, &name, root, timeout) {
        Ok(captured) => judged(&name, &captured),
        Err(problem) => (Vec::new(), Some(problem)),
    };
    DoctorRun {
        name,
        lines,
        problem,
    }
}

fn captured(
    plugin: &Plugin,
    name: &str,
    root: bool,
    timeout: Duration,
) -> Result<Captured, ForkProblem> {
    let variables = [(ROOT_VARIABLE, if root { "1" } else { "0" })];
    let captured = ask(plugin, DOCTOR_FLAG, &variables, timeout)
        .map_err(|source| ForkProblem::Spawn {
            name: name.to_owned(),
            source,
        })?
        .ok_or_else(|| ForkProblem::TimedOut {
            name: name.to_owned(),
            timeout,
        })?;

    if captured.overflowed {
        return Err(ForkProblem::TooLong {
            name: name.to_owned(),
        });
    }
    Ok(captured)
}

fn judged(name: &str, captured: &Captured) -> (Vec<DoctorLine>, Option<ForkProblem>) {
    let stdout = String::from_utf8_lossy(&captured.stdout);
    let mut lines = Vec::new();
    for text in stdout.lines().filter(|text| !text.trim().is_empty()) {
        match DoctorLine::parse(text) {
            Ok(line) => lines.push(line),
            Err(error) => return (lines, Some(ForkProblem::InvalidLine(error))),
        }
    }

    if !captured.status.success() {
        let failed = ForkProblem::Failed {
            name: name.to_owned(),
            status: captured.status,
        };
        return (lines, Some(failed));
    }
    if lines.is_empty() {
        let silent = ForkProblem::NoCheck {
            name: name.to_owned(),
        };
        return (lines, Some(silent));
    }
    (lines, None)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Instant;

    use feanor_contracts::plugin::DoctorStatus;

    use super::*;
    use crate::infra::find::tests::command;

    fn fork(dir: &Path, name: &str, doctor: bool, script: &str) {
        let field = if doctor { r#","doctor":true"# } else { "" };
        let describe = format!(r#"{{"contract":1,"name":"{name}","summary":"s"{field}}}"#);
        command(
            dir,
            &format!("feanor-{name}"),
            &format!(
                "if [ \"$1\" = --feanor-describe ]; then\n  echo '{describe}'\n  exit 0\nfi\n{script}"
            ),
        );
    }

    fn runs(dir: &Path, timeout: Duration) -> Vec<DoctorRun> {
        let forks = DoctorForks {
            dirs: vec![dir.to_path_buf()],
            builtins: vec!["doctor".to_owned()],
            timeout,
        };
        let mut runs = Vec::new();
        forks
            .run(true, &mut |run| {
                runs.push(run);
                Ok(())
            })
            .unwrap();
        runs
    }

    fn problem(run: &DoctorRun) -> Option<String> {
        run.problem.as_ref().map(ToString::to_string)
    }

    #[test]
    fn only_the_forks_that_join_the_doctor_run_with_the_root_and_contract_variables() {
        let dir = tempfile::tempdir().unwrap();
        fork(
            dir.path(),
            "backup",
            true,
            r#"echo '{"status":"WARN","check":"Backup age","detail":"root='"$FEANOR_DOCTOR_ROOT"' contract='"$FEANOR_CONTRACT"'"}'"#,
        );
        fork(
            dir.path(),
            "hello",
            false,
            r#"echo '{"status":"FAIL","check":"Hello","detail":"must not run"}'"#,
        );

        let runs = runs(dir.path(), Duration::from_secs(5));

        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        assert_eq!(run.name, "feanor-backup");
        assert_eq!(problem(run), None);
        assert_eq!(run.lines.len(), 1);
        assert_eq!(run.lines[0].status, DoctorStatus::Warn);
        assert_eq!(run.lines[0].detail, "root=1 contract=1");
    }

    #[test]
    fn an_invalid_line_stops_the_run_after_the_valid_ones() {
        let dir = tempfile::tempdir().unwrap();
        fork(
            dir.path(),
            "broken",
            true,
            r#"echo '{"status":"OK","check":"First","detail":"fine"}'
echo 'not json'
echo '{"status":"OK","check":"Never","detail":"after"}'"#,
        );

        let runs = runs(dir.path(), Duration::from_secs(5));

        assert_eq!(runs[0].lines.len(), 1);
        assert!(
            problem(&runs[0])
                .unwrap()
                .starts_with("printed an invalid line: expected ident")
        );
    }

    #[test]
    fn a_fork_that_exits_non_zero_or_prints_nothing_has_a_problem() {
        let dir = tempfile::tempdir().unwrap();
        fork(dir.path(), "crash", true, "exit 1");
        fork(dir.path(), "silent", true, "exit 0");

        let problems: Vec<Option<String>> = runs(dir.path(), Duration::from_secs(5))
            .iter()
            .map(problem)
            .collect();

        assert_eq!(
            problems,
            vec![
                Some("`feanor-crash --feanor-doctor` failed (exit status: 1)".to_owned()),
                Some("`feanor-silent --feanor-doctor` printed no check".to_owned()),
            ]
        );
    }

    #[test]
    fn a_fork_that_never_stops_printing_is_cut() {
        let dir = tempfile::tempdir().unwrap();
        fork(
            dir.path(),
            "chatty",
            true,
            r#"yes '{"status":"OK","check":"Chatty","detail":"again"}'"#,
        );

        let runs = runs(dir.path(), Duration::from_secs(5));

        assert_eq!(runs[0].lines, Vec::new());
        assert_eq!(
            problem(&runs[0]).as_deref(),
            Some(
                "`feanor-chatty --feanor-doctor` printed more than 1048576 bytes, its output was cut"
            )
        );
    }

    #[test]
    fn a_fork_that_hangs_is_stopped() {
        let dir = tempfile::tempdir().unwrap();
        fork(dir.path(), "sleepy", true, "sleep 30");
        let started = Instant::now();

        let runs = runs(dir.path(), Duration::from_millis(300));

        assert_eq!(
            problem(&runs[0]).as_deref(),
            Some("`feanor-sleepy --feanor-doctor` did not answer within 0.3s and was stopped")
        );
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
