use crate::interrupt;
use crate::invocation::Invocation;
use crate::process::run_error::RunError;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Answer {
    #[must_use]
    pub fn ok(stdout: &str) -> Self {
        Self {
            code: Some(0),
            stdout: stdout.to_owned(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn failed(stderr: &str) -> Self {
        Self {
            code: Some(1),
            stderr: stderr.to_owned(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn exited(code: i32) -> Self {
        Self {
            code: Some(code),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn killed(signal: i32) -> Self {
        Self {
            signal: Some(signal),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn succeeded(&self) -> bool {
        self.code == Some(0)
    }

    #[must_use]
    pub fn exit_code(&self) -> u8 {
        if let Some(signal) = self.signal {
            return interrupt::exit_code(signal);
        }
        self.code
            .and_then(|code| u8::try_from(code).ok())
            .unwrap_or(1)
    }

    #[must_use]
    pub fn death_of(&self, program: &str) -> Option<String> {
        self.signal
            .map(|signal| format!("{program} was killed by signal {signal}"))
    }

    #[must_use]
    pub fn output(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }

    #[must_use]
    pub fn line(&self) -> &str {
        self.stdout.trim_end_matches('\n')
    }
}

pub trait Commands {
    fn run(&self, invocation: &Invocation) -> Result<Answer, RunError>;
}
