use std::io;

use zeroize::Zeroizing;

use crate::interrupt::{Interrupted, SIGINT};

pub trait Interactive {
    fn print(&mut self, text: &str);
    fn line(&mut self, prompt: &str) -> Result<String, InteractError>;
    fn secret(&mut self, prompt: &str) -> Result<Zeroizing<String>, InteractError>;
    fn checkpoint(&self) -> Result<(), Interrupted>;

    fn say(&mut self, text: &str) {
        self.print(&format!("{text}\n"));
    }

    fn confirm(&mut self, prompt: &str, rule: Confirm) -> Result<bool, InteractError> {
        self.line(prompt).map(|reply| rule.accepts(&reply))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    YesWord,
    LeadingY,
    UnlessLeadingN,
}

impl Confirm {
    #[must_use]
    pub fn accepts(self, reply: &str) -> bool {
        match self {
            Self::YesWord => reply.eq_ignore_ascii_case("y") || reply.eq_ignore_ascii_case("yes"),
            Self::LeadingY => reply.starts_with(['y', 'Y']),
            Self::UnlessLeadingN => !reply.starts_with(['n', 'N']),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum InteractError {
    #[error(transparent)]
    Interrupted(#[from] Interrupted),
    #[error("the input ended before an answer")]
    Closed,
    #[error("{0}")]
    Io(#[source] io::Error),
}

impl From<io::Error> for InteractError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::Interrupted => Self::Interrupted(Interrupted(SIGINT)),
            io::ErrorKind::UnexpectedEof => Self::Closed,
            _ => Self::Io(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_keeps_each_accept_rule() {
        let rules = [Confirm::YesWord, Confirm::LeadingY, Confirm::UnlessLeadingN];
        for (reply, accepted) in [
            ("", [false, false, true]),
            ("y", [true, true, true]),
            ("Y", [true, true, true]),
            ("yes", [true, true, true]),
            ("YES", [true, true, true]),
            ("yEs", [true, true, true]),
            ("ye", [false, true, true]),
            ("yess", [false, true, true]),
            ("yes please", [false, true, true]),
            ("yeah", [false, true, true]),
            ("n", [false, false, false]),
            ("no", [false, false, false]),
            ("No", [false, false, false]),
            ("maybe", [false, false, true]),
        ] {
            assert_eq!(rules.map(|rule| rule.accepts(reply)), accepted, "{reply:?}");
        }
    }

    #[test]
    fn only_y_or_yes_in_any_case_accepts() {
        for answer in ["y", "Y", "yes", "YES", "yEs"] {
            assert!(Confirm::YesWord.accepts(answer), "{answer}");
        }
        for answer in ["", "n", "no", "ye", "yess", "yes please"] {
            assert!(!Confirm::YesWord.accepts(answer), "{answer}");
        }
    }
}
