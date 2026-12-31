use std::collections::VecDeque;
use std::io;

use feanor_kit::interrupt::{Flag, Interrupted};
use feanor_kit::{InteractError, Interactive};
use zeroize::Zeroizing;

pub struct Typed {
    pub answers: VecDeque<io::Result<String>>,
    pub prompts: Vec<String>,
    pub said: String,
    pub interrupt: Flag,
}

impl Typed {
    pub fn new(answers: &[&str]) -> Self {
        Self {
            answers: answers
                .iter()
                .map(|&answer| Ok(answer.to_owned()))
                .collect(),
            prompts: Vec::new(),
            said: String::new(),
            interrupt: Flag::default(),
        }
    }

    pub fn then_fail(mut self, kind: io::ErrorKind) -> Self {
        self.answers.push_back(Err(kind.into()));
        self
    }

    pub fn stopped_by(mut self, interrupt: &Flag) -> Self {
        self.interrupt = interrupt.clone();
        self
    }
}

impl Interactive for Typed {
    fn print(&mut self, text: &str) {
        self.said.push_str(text);
    }

    fn line(&mut self, prompt: &str) -> Result<String, InteractError> {
        self.prompts.push(prompt.to_owned());
        let answer = self
            .answers
            .pop_front()
            .unwrap_or_else(|| Err(io::ErrorKind::UnexpectedEof.into()));
        self.checkpoint()?;
        Ok(answer?)
    }

    fn secret(&mut self, prompt: &str) -> Result<Zeroizing<String>, InteractError> {
        self.line(prompt).map(Zeroizing::new)
    }

    fn checkpoint(&self) -> Result<(), Interrupted> {
        self.interrupt.checkpoint()
    }
}
