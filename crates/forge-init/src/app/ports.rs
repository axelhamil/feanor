use std::io::{self, Write};
use std::path::{Path, PathBuf};

use forge_kit::interrupt::Flag;
use forge_kit::{Answer, Commands, Files, Invocation, RunError, Storage, Terminal};

use crate::app::run::Stop;

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub files: &'a dyn Files,
    pub storage: &'a dyn Storage,
    pub terminal: &'a mut dyn Terminal,
    pub interrupt: &'a Flag,
    pub enter: &'a dyn Fn(&Path) -> io::Result<PathBuf>,
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
}

impl Ports<'_> {
    pub(crate) fn checkpoint(&self) -> Result<(), Stop> {
        self.interrupt.checkpoint().map_err(Stop::from)
    }

    pub(crate) fn run(&self, invocation: &Invocation) -> Result<Result<Answer, RunError>, Stop> {
        let answer = self.commands.run(invocation);
        self.checkpoint()?;
        Ok(answer)
    }

    pub(crate) fn warn(&mut self, text: &str) {
        let _ = writeln!(self.err, "{text}");
    }
}
