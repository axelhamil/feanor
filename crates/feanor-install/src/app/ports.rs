use feanor_kit::interrupt::Interrupted;
use feanor_kit::{Answer, Commands, Files, Interactive, Invocation, Storage};

use crate::error::Error;
use crate::settings::Config;

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub files: &'a dyn Files,
    pub storage: &'a dyn Storage,
    pub terminal: &'a mut dyn Interactive,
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

    pub(crate) fn start(&self, invocation: &Invocation) -> Result<Answer, Error> {
        let ran = self.commands.run(invocation);
        self.checkpoint()?;
        ran.map_err(Error::StepNotRun)
    }
}

pub(crate) struct Session<'p, 'a> {
    pub config: &'p Config,
    pub ports: &'p mut Ports<'a>,
}

impl Session<'_, '_> {
    pub(crate) fn title(&mut self, text: &str) {
        self.ports.terminal.say(&format!("\n{text}"));
    }

    pub(crate) fn print(&mut self, text: &str) {
        self.ports.terminal.print(text);
    }

    pub(crate) fn checkpoint(&self) -> Result<(), Interrupted> {
        self.ports.checkpoint()
    }

    pub(crate) fn succeed(&self, invocation: &Invocation) -> Result<(), Error> {
        let answer = self.ports.start(invocation)?;
        if answer.succeeded() {
            return Ok(());
        }
        Err(Error::ChildFailed(answer.exit_code()))
    }
}
