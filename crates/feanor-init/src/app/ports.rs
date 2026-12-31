use std::io::{self, Write};
use std::path::{Path, PathBuf};

use feanor_kit::interrupt::Interrupted;
use feanor_kit::{Answer, Commands, Files, Interactive, Invocation, Storage};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Environment {
    pub upstream: String,
    pub runtime_dir: Option<PathBuf>,
    pub temp_dir: PathBuf,
    pub language: String,
    pub nix_on_path: bool,
    pub unique: String,
}

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub files: &'a dyn Files,
    pub storage: &'a dyn Storage,
    pub terminal: &'a mut dyn Interactive,
    pub enter: &'a dyn Fn(&Path) -> io::Result<PathBuf>,
    pub out: &'a mut dyn Write,
}

impl Ports<'_> {
    pub(crate) fn checkpoint(&self) -> Result<(), Interrupted> {
        self.terminal.checkpoint()
    }

    pub(crate) fn run(&self, invocation: &Invocation) -> Result<Answer, Interrupted> {
        let answer = self.commands.run(invocation);
        self.checkpoint()?;
        Ok(answer.unwrap_or_default())
    }

    pub(crate) fn warn(&mut self, text: &str) {
        self.terminal.say(text);
    }
}
