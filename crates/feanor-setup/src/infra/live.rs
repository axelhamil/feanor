#![expect(clippy::disallowed_methods)]

use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use feanor_kit::Invocation;

use crate::app::ports::LiveCommands;

pub struct LiveProcesses;

impl LiveCommands for LiveProcesses {
    fn follow(
        &self,
        invocation: &Invocation,
        log: &Path,
        on_line: &mut dyn FnMut(&str),
    ) -> io::Result<bool> {
        let mut log = OpenOptions::new().create(true).append(true).open(log)?;
        let (reader, writer) = io::pipe()?;
        let mut command = Command::new(&invocation.program);
        command
            .args(&invocation.args)
            .envs(invocation.env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer);
        let mut child = command.spawn()?;
        drop(command);

        let mut reader = BufReader::new(reader);
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line)? > 0 {
            let _ = log.write_all(&line);
            on_line(printable(&line).trim_end());
            line.clear();
        }
        Ok(child.wait()?.success())
    }
}

fn printable(line: &[u8]) -> String {
    let text = String::from_utf8_lossy(line);
    let last_state = text.trim_end().rsplit('\r').next().unwrap_or_default();
    last_state
        .chars()
        .filter(|character| !character.is_control())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_outputs_reach_the_log_and_the_caller_line_by_line() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("install.log");
        let script = "echo out; echo err >&2; printf '1 %%\\r2 %%'; exit 3";

        let mut seen = Vec::new();
        let succeeded = LiveProcesses
            .follow(&Invocation::new("sh", &["-c", script]), &log, &mut |line| {
                seen.push(line.to_owned());
            })
            .unwrap();

        assert!(!succeeded);
        assert_eq!(seen, ["out", "err", "2 %"]);
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "out\nerr\n1 %\r2 %");
    }
}
