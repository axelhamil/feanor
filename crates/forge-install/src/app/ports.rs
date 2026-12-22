use std::io::{self, Write};

use zeroize::Zeroizing;

use forge_kit::interrupt::{Flag, Interrupted, SIGINT};
use forge_kit::{Answer, Commands, Files, Invocation, RunError, Storage, Terminal};

use crate::app::run::Stop;
use crate::settings::Config;

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub files: &'a dyn Files,
    pub storage: &'a dyn Storage,
    pub terminal: &'a mut dyn Terminal,
    pub interrupt: &'a Flag,
    pub out: &'a mut dyn Write,
}

pub(crate) struct Session<'p, 'a> {
    pub config: &'p Config,
    pub ports: &'p mut Ports<'a>,
}

impl Session<'_, '_> {
    pub fn say(&mut self, text: &str) {
        let _ = write!(self.ports.out, "\n{text}\n");
    }

    pub fn print(&mut self, text: &str) {
        let _ = write!(self.ports.out, "{text}");
    }

    pub fn checkpoint(&self) -> Result<(), Stop> {
        self.ports.interrupt.checkpoint().map_err(Stop::from)
    }

    pub fn run(&self, invocation: &Invocation) -> Result<Result<Answer, RunError>, Stop> {
        let answer = self.ports.commands.run(invocation);
        self.checkpoint()?;
        Ok(answer)
    }

    pub fn line(&mut self, prompt: &str) -> Result<String, Stop> {
        let answer = self.ports.terminal.line(prompt);
        self.answered(answer)
    }

    pub fn secret(&mut self, prompt: &str) -> Result<Zeroizing<String>, Stop> {
        let answer = self.ports.terminal.secret(prompt);
        self.answered(answer)
    }

    fn answered<T>(&self, answer: io::Result<T>) -> Result<T, Stop> {
        self.checkpoint()?;
        answer.map_err(|error| match error.kind() {
            io::ErrorKind::Interrupted => Interrupted(SIGINT).into(),
            io::ErrorKind::UnexpectedEof => Stop::Quit(1),
            _ => Stop::Refused(error.to_string()),
        })
    }
}
