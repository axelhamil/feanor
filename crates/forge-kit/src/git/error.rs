use crate::error::coded::Coded;
use crate::ports::commands::Answer;
use crate::process::run_error::RunError;

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("cannot {action}: {source}")]
    Run {
        action: &'static str,
        #[source]
        source: RunError,
    },
    #[error("cannot {action}: {}", answer.output().trim())]
    Refused {
        action: &'static str,
        answer: Answer,
    },
}

impl Coded for GitError {
    fn code(&self) -> &'static str {
        match self {
            Self::Run { .. } => "GIT_RUN_PROVIDER_FAILURE",
            Self::Refused { .. } => "GIT_ANSWER_PROVIDER_FAILURE",
        }
    }
}
