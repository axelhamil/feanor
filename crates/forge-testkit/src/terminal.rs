use std::collections::VecDeque;
use std::io;

use forge_kit::Terminal;
use zeroize::Zeroizing;

pub struct Typed {
    pub answers: VecDeque<io::Result<String>>,
    pub prompts: Vec<String>,
}

impl Typed {
    pub fn new(answers: &[&str]) -> Self {
        Self {
            answers: answers
                .iter()
                .map(|&answer| Ok(answer.to_owned()))
                .collect(),
            prompts: Vec::new(),
        }
    }

    pub fn then_fail(mut self, kind: io::ErrorKind) -> Self {
        self.answers.push_back(Err(kind.into()));
        self
    }
}

impl Terminal for Typed {
    fn line(&mut self, prompt: &str) -> io::Result<String> {
        self.prompts.push(prompt.to_owned());
        self.answers
            .pop_front()
            .unwrap_or_else(|| Err(io::ErrorKind::UnexpectedEof.into()))
    }

    fn secret(&mut self, prompt: &str) -> io::Result<Zeroizing<String>> {
        self.line(prompt).map(Zeroizing::new)
    }

    fn is_interactive(&self) -> bool {
        true
    }
}
