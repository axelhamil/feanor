use std::io;

use crate::error::coded::Coded;

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("cannot run {program}: {source}")]
    Spawn {
        program: String,
        #[source]
        source: io::Error,
    },
    #[error("timed out")]
    TimedOut,
    #[error("printed more than {limit} bytes")]
    Overflowed { limit: u64 },
}

impl Coded for RunError {
    fn code(&self) -> &'static str {
        match self {
            Self::Spawn { .. } => "COMMAND_SPAWN_PROVIDER_FAILURE",
            Self::TimedOut => "COMMAND_TIMEOUT_UNAVAILABLE",
            Self::Overflowed { .. } => "COMMAND_OUTPUT_INVALID",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::OUTPUT_LIMIT;

    #[test]
    fn run_errors_keep_their_text() {
        let spawn = RunError::Spawn {
            program: "nvd".to_owned(),
            source: io::Error::from_raw_os_error(2),
        };

        assert_eq!(
            spawn.to_string(),
            "cannot run nvd: No such file or directory (os error 2)"
        );
        assert_eq!(RunError::TimedOut.to_string(), "timed out");
        assert_eq!(
            RunError::Overflowed {
                limit: OUTPUT_LIMIT
            }
            .to_string(),
            "printed more than 1048576 bytes"
        );
    }
}
