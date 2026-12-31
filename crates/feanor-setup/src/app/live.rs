use std::collections::VecDeque;
use std::path::Path;
use std::time::Duration;

use feanor_kit::{Answer, Invocation};

use crate::app::ports::Ports;
use crate::domain::progress::Progress;
use crate::error::Error;
use crate::settings::LOG;

const LAST_LINES: usize = 10;
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(3600);
const CAPTURE_LIMIT: u64 = 16 * 1024 * 1024;

pub(crate) struct Live<'l, 'p> {
    pub ports: &'l Ports<'p>,
    pub progress: Progress,
    pub show: &'l mut dyn FnMut(&Progress) -> Result<(), Error>,
}

impl Live<'_, '_> {
    pub(crate) fn follow(&mut self, invocation: &Invocation) -> Result<(), Error> {
        let mut last_lines: VecDeque<String> = VecDeque::new();
        let mut shown = Ok(());
        let (progress, show) = (&mut self.progress, &mut self.show);
        let followed = self
            .ports
            .live
            .follow(invocation, Path::new(LOG), &mut |line| {
                if line.trim().is_empty() {
                    return;
                }
                if last_lines.len() == LAST_LINES {
                    last_lines.pop_front();
                }
                last_lines.push_back(line.to_owned());
                progress.read(line);
                if shown.is_ok() {
                    shown = show(progress);
                }
            });
        self.ports.interrupt.checkpoint()?;
        shown?;

        let succeeded = followed.map_err(|source| Error::NotFollowed {
            program: invocation.program.clone(),
            source,
        })?;
        if succeeded {
            return Ok(());
        }
        Err(Error::CommandFailed {
            program: invocation.program.clone(),
            output: Vec::from(last_lines).join("\n"),
        })
    }

    pub(crate) fn capture(&self, invocation: Invocation) -> Result<Answer, Error> {
        let invocation = invocation
            .timeout(CAPTURE_TIMEOUT)
            .output_limit(CAPTURE_LIMIT);
        let answer = self.ports.commands.run(&invocation);
        self.ports.interrupt.checkpoint()?;
        let answer = answer.map_err(Error::NotStarted)?;
        let _ = self
            .ports
            .storage
            .append(Path::new(LOG), answer.stderr.as_bytes());
        if answer.succeeded() {
            return Ok(answer);
        }

        let lines: Vec<&str> = answer.stderr.lines().collect();
        let kept = lines.len().saturating_sub(LAST_LINES);
        Err(Error::CommandFailed {
            program: invocation.program,
            output: lines.into_iter().skip(kept).collect::<Vec<_>>().join("\n"),
        })
    }
}
