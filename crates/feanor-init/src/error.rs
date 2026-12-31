use std::io;
use std::path::{Path, PathBuf};

use feanor_kit::interrupt::Interrupted;
use feanor_kit::{Coded, Exit, PatternInvalid, ProviderFailure, RunError};

use crate::domain::answers::AnswerRejected;
use crate::domain::options::ParseError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Arguments(#[from] ParseError),
    #[error("cannot watch for interrupts: {0}")]
    Signals(#[source] io::Error),
    #[error("run it inside a git checkout of your fork")]
    NotACheckout,
    #[error(
        "{template} is missing: init starts from the {example}, which a previous run already replaced"
    )]
    TemplateMissing {
        template: &'static str,
        example: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("cannot read {index}, which lists the folders next to it: {source}")]
    IndexMissing {
        index: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("{0} is not a set with one `name = ./folder;` per line, so init cannot add yours")]
    IndexInvalid(&'static str),
    #[error("--{flag}: {reason}")]
    Answer {
        flag: String,
        #[source]
        reason: AnswerRejected,
    },
    #[error("--{0} is required with --yes")]
    AnswerRequired(String),
    #[error("--email is required with --yes (--email '' for none)")]
    EmailRequired,
    #[error("no answer for {prompt}: pass --{flag}, or --yes for the defaults")]
    NoAnswer { prompt: String, flag: String },
    #[error("cannot create {}: it already exists", .0.display())]
    KeyFolderExists(PathBuf),
    #[error("ssh-keygen cannot write {}: {source}", path.display())]
    KeygenNotRun {
        path: PathBuf,
        #[source]
        source: RunError,
    },
    #[error("ssh-keygen cannot write {}: {complaint}", path.display())]
    KeygenFailed { path: PathBuf, complaint: String },
    #[error("cannot read the public key {}", .0.display())]
    PublicKey(PathBuf),
    #[error("git {0} failed")]
    Git(String),
    #[error("cannot print the next steps: {0}")]
    NextSteps(#[source] io::Error),
    #[error(transparent)]
    System(#[from] ProviderFailure),
    #[error(transparent)]
    Pattern(#[from] PatternInvalid),
    #[error(transparent)]
    Interrupted(#[from] Interrupted),
    #[error("{}", with_kept_key(source, file))]
    KeyKept { source: Box<Error>, file: PathBuf },
}

impl Error {
    pub(crate) fn is_silent(&self) -> bool {
        matches!(self, Self::Interrupted(_))
    }

    pub(crate) fn keeping_key(self, file: &Path) -> Self {
        Self::KeyKept {
            source: Box::new(self),
            file: file.to_owned(),
        }
    }
}

fn with_kept_key(reason: &Error, file: &Path) -> String {
    let kept = format!(
        "the deploy signing key is kept in {}, its public key may already be in the signers of your hosts",
        file.display()
    );
    if reason.is_silent() {
        return kept;
    }
    format!("{reason}\nfeanor init: {kept}")
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Arguments(_) => "INIT_ARGS_USAGE",
            Self::Signals(_) => "INIT_SIGNALS_PROVIDER_FAILURE",
            Self::NotACheckout => "INIT_CHECKOUT_NOT_FOUND",
            Self::TemplateMissing { .. } => "INIT_TEMPLATE_NOT_FOUND",
            Self::IndexMissing { .. } => "INIT_INDEX_NOT_FOUND",
            Self::IndexInvalid(_) => "INIT_INDEX_INVALID",
            Self::Answer { .. } => "INIT_ANSWER_INVALID",
            Self::AnswerRequired(_) | Self::EmailRequired | Self::NoAnswer { .. } => {
                "INIT_ANSWER_NOT_FOUND"
            }
            Self::KeyFolderExists(_) => "INIT_KEY_FOLDER_REFUSED",
            Self::KeygenNotRun { .. } | Self::KeygenFailed { .. } => "INIT_KEYGEN_PROVIDER_FAILURE",
            Self::PublicKey(_) => "INIT_PUBLIC_KEY_INVALID",
            Self::Git(_) => "INIT_GIT_PROVIDER_FAILURE",
            Self::NextSteps(_) => "INIT_OUTPUT_PROVIDER_FAILURE",
            Self::System(failure) => failure.code(),
            Self::Pattern(invalid) => invalid.code(),
            Self::Interrupted(interrupted) => interrupted.code(),
            Self::KeyKept { source, .. } => source.code(),
        }
    }

    fn exit(&self) -> Exit {
        match self {
            Self::Interrupted(interrupted) => interrupted.exit(),
            Self::KeyKept { source, .. } => source.exit(),
            _ => Exit::of_code(self.code()),
        }
    }
}

#[cfg(test)]
mod tests {
    use feanor_kit::Pattern;
    use feanor_kit::interrupt::SIGINT;

    use super::*;

    const KEY: &str = "/run/deploy";

    fn failure() -> io::Error {
        io::ErrorKind::Other.into()
    }

    fn broken_pattern() -> PatternInvalid {
        Pattern::new("(").is_match("").unwrap_err()
    }

    fn assert_table(table: Vec<(Error, &str, u8)>) {
        for (error, code, exit) in table {
            assert_eq!((error.code(), error.exit().code()), (code, exit));
        }
    }

    #[test]
    fn every_code_of_a_refusal_maps_to_its_exit() {
        let text = || "host".to_owned();
        assert_table(vec![
            (ParseError::Missing(text()).into(), "INIT_ARGS_USAGE", 2),
            (ParseError::Unknown(text()).into(), "INIT_ARGS_USAGE", 2),
            (Error::NotACheckout, "INIT_CHECKOUT_NOT_FOUND", 1),
            (
                Error::TemplateMissing {
                    template: "default.nix",
                    example: "example host",
                    source: failure(),
                },
                "INIT_TEMPLATE_NOT_FOUND",
                1,
            ),
            (
                Error::IndexMissing {
                    index: "default.nix",
                    source: failure(),
                },
                "INIT_INDEX_NOT_FOUND",
                1,
            ),
            (Error::IndexInvalid("default.nix"), "INIT_INDEX_INVALID", 1),
            (
                Error::Answer {
                    flag: text(),
                    reason: AnswerRejected::HostName,
                },
                "INIT_ANSWER_INVALID",
                1,
            ),
            (Error::AnswerRequired(text()), "INIT_ANSWER_NOT_FOUND", 1),
            (Error::EmailRequired, "INIT_ANSWER_NOT_FOUND", 1),
            (
                Error::NoAnswer {
                    prompt: text(),
                    flag: text(),
                },
                "INIT_ANSWER_NOT_FOUND",
                1,
            ),
            (
                Error::KeyFolderExists(PathBuf::from(KEY)),
                "INIT_KEY_FOLDER_REFUSED",
                1,
            ),
            (Interrupted(SIGINT).into(), "SIGNAL_INTERRUPTED", 130),
        ]);
    }

    #[test]
    fn every_code_of_a_failure_maps_to_its_exit() {
        let path = || PathBuf::from(KEY);
        assert_table(vec![
            (
                Error::Signals(failure()),
                "INIT_SIGNALS_PROVIDER_FAILURE",
                1,
            ),
            (
                Error::KeygenNotRun {
                    path: path(),
                    source: RunError::TimedOut,
                },
                "INIT_KEYGEN_PROVIDER_FAILURE",
                1,
            ),
            (
                Error::KeygenFailed {
                    path: path(),
                    complaint: String::new(),
                },
                "INIT_KEYGEN_PROVIDER_FAILURE",
                1,
            ),
            (Error::PublicKey(path()), "INIT_PUBLIC_KEY_INVALID", 1),
            (Error::Git("add".to_owned()), "INIT_GIT_PROVIDER_FAILURE", 1),
            (
                Error::NextSteps(failure()),
                "INIT_OUTPUT_PROVIDER_FAILURE",
                1,
            ),
            (
                ProviderFailure {
                    action: "write",
                    path: path(),
                    source: failure(),
                }
                .into(),
                "SYSTEM_PROVIDER_FAILURE",
                1,
            ),
            (broken_pattern().into(), "PATTERN_INVALID", 1),
        ]);
    }

    #[test]
    fn a_kept_key_keeps_the_code_and_the_exit_of_what_stopped_the_run() {
        assert_table(vec![
            (
                Error::NotACheckout.keeping_key(Path::new(KEY)),
                "INIT_CHECKOUT_NOT_FOUND",
                1,
            ),
            (
                Error::from(Interrupted(SIGINT)).keeping_key(Path::new(KEY)),
                "SIGNAL_INTERRUPTED",
                130,
            ),
        ]);
    }
}
