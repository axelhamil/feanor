use std::io::{self, Write};
use std::path::{Path, PathBuf};

use forge_kit::interrupt::{Flag, Interrupted};
use forge_kit::{Answer, Commands, Files, Invocation, Storage, Terminal};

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
    pub(crate) fn checkpoint(&self) -> Result<(), Interrupted> {
        self.interrupt.checkpoint()
    }

    pub(crate) fn run(&self, invocation: &Invocation) -> Result<Answer, Interrupted> {
        let answer = self.commands.run(invocation);
        self.checkpoint()?;
        Ok(answer.unwrap_or_default())
    }

    pub(crate) fn warn(&mut self, text: &str) {
        let _ = writeln!(self.err, "{text}");
    }
}
