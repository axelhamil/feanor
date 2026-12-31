use std::io;

use feanor_kit::{Coded, PatternInvalid, RunError};

use crate::app::sync::{BASE, BOT_NAME};
use crate::domain::args::ParseError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Arguments(#[from] ParseError),
    #[error("run it inside your fork's checkout")]
    NotACheckout,
    #[error("cannot read the tags of {0}")]
    Tags(String),
    #[error("cannot fetch {tag} from {url}")]
    FetchRelease { tag: String, url: String },
    #[error("cannot fetch the main branch of origin")]
    FetchMain,
    #[error(
        "{0} already exists here: push it, or delete it with git branch -D {0} to prepare it again"
    )]
    BranchExists(String),
    #[error("commit or stash your changes first")]
    UncommittedChanges,
    #[error("cannot tell whether this checkout has changes: {0}")]
    Status(String),
    #[error("cannot tell whether this checkout has changes: {0}")]
    StatusNotRun(#[source] RunError),
    #[error("cannot set the git identity of {name}", name = BOT_NAME)]
    Identity,
    #[error("cannot tell which commit HEAD is on")]
    Head,
    #[error("cannot create {0} from {base}", base = BASE)]
    CreateBranch(String),
    #[error("cannot merge {tag} into {base}: {complaint}", base = BASE)]
    Merge { tag: String, complaint: String },
    #[error("cannot merge {tag} into {base}: {source}", base = BASE)]
    MergeNotRun {
        tag: String,
        #[source]
        source: RunError,
    },
    #[error(
        "{tag} conflicts with the main branch of this fork in: {files}. Merge it by hand: git switch -c {branch} {base} && git merge --no-ff {tag}, resolve the conflicts and commit, then git push -u origin {branch} and open its pull request against main",
        base = BASE
    )]
    Conflicts {
        tag: String,
        files: String,
        branch: String,
    },
    #[error("cannot read the URL of origin")]
    Origin,
    #[error("cannot push {0} to origin")]
    Push(String),
    #[error("cannot write the pull request body of {tag}")]
    Body {
        tag: String,
        #[source]
        source: Option<io::Error>,
    },
    #[error("gh pr create failed: {0} is on origin, open its pull request by hand")]
    PullRequest(String),
    #[error(transparent)]
    Pattern(#[from] PatternInvalid),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Arguments(_) => "UPSTREAM_ARGS_USAGE",
            Self::NotACheckout => "UPSTREAM_CHECKOUT_NOT_FOUND",
            Self::Tags(_) => "UPSTREAM_TAGS_PROVIDER_FAILURE",
            Self::FetchRelease { .. } | Self::FetchMain => "UPSTREAM_FETCH_PROVIDER_FAILURE",
            Self::BranchExists(_) => "UPSTREAM_BRANCH_REFUSED",
            Self::UncommittedChanges => "UPSTREAM_CHANGES_REFUSED",
            Self::Status(_) | Self::StatusNotRun(_) => "UPSTREAM_STATUS_PROVIDER_FAILURE",
            Self::Identity => "UPSTREAM_IDENTITY_PROVIDER_FAILURE",
            Self::Head => "UPSTREAM_HEAD_NOT_FOUND",
            Self::CreateBranch(_) => "UPSTREAM_BRANCH_PROVIDER_FAILURE",
            Self::Merge { .. } | Self::MergeNotRun { .. } => "UPSTREAM_MERGE_PROVIDER_FAILURE",
            Self::Conflicts { .. } => "UPSTREAM_CONFLICTS_REFUSED",
            Self::Origin => "UPSTREAM_ORIGIN_NOT_FOUND",
            Self::Push(_) => "UPSTREAM_PUSH_PROVIDER_FAILURE",
            Self::Body { .. } => "UPSTREAM_BODY_PROVIDER_FAILURE",
            Self::PullRequest(_) => "UPSTREAM_PULL_REQUEST_PROVIDER_FAILURE",
            Self::Pattern(invalid) => invalid.code(),
        }
    }
}

#[cfg(test)]
mod tests {
    use feanor_kit::Pattern;

    use super::*;

    fn assert_table(table: Vec<(Error, &str, u8)>) {
        for (error, code, exit) in table {
            assert_eq!((error.code(), error.exit().code()), (code, exit));
        }
    }

    #[test]
    fn every_code_of_a_refusal_maps_to_its_exit() {
        let text = || "v2.0.0".to_owned();
        assert_table(vec![
            (ParseError::Unknown(text()).into(), "UPSTREAM_ARGS_USAGE", 2),
            (
                ParseError::TwoStarters(text(), text()).into(),
                "UPSTREAM_ARGS_USAGE",
                2,
            ),
            (Error::NotACheckout, "UPSTREAM_CHECKOUT_NOT_FOUND", 1),
            (Error::BranchExists(text()), "UPSTREAM_BRANCH_REFUSED", 1),
            (Error::UncommittedChanges, "UPSTREAM_CHANGES_REFUSED", 1),
            (Error::Head, "UPSTREAM_HEAD_NOT_FOUND", 1),
            (
                Error::Conflicts {
                    tag: text(),
                    files: text(),
                    branch: text(),
                },
                "UPSTREAM_CONFLICTS_REFUSED",
                1,
            ),
            (Error::Origin, "UPSTREAM_ORIGIN_NOT_FOUND", 1),
        ]);
    }

    #[test]
    fn every_code_of_a_failure_maps_to_its_exit() {
        let text = || "v2.0.0".to_owned();
        let broken = Pattern::new("(").is_match("").unwrap_err();
        assert_table(vec![
            (Error::Tags(text()), "UPSTREAM_TAGS_PROVIDER_FAILURE", 1),
            (
                Error::FetchRelease {
                    tag: text(),
                    url: text(),
                },
                "UPSTREAM_FETCH_PROVIDER_FAILURE",
                1,
            ),
            (Error::FetchMain, "UPSTREAM_FETCH_PROVIDER_FAILURE", 1),
            (Error::Status(text()), "UPSTREAM_STATUS_PROVIDER_FAILURE", 1),
            (
                Error::StatusNotRun(RunError::TimedOut),
                "UPSTREAM_STATUS_PROVIDER_FAILURE",
                1,
            ),
            (Error::Identity, "UPSTREAM_IDENTITY_PROVIDER_FAILURE", 1),
            (
                Error::CreateBranch(text()),
                "UPSTREAM_BRANCH_PROVIDER_FAILURE",
                1,
            ),
            (
                Error::Merge {
                    tag: text(),
                    complaint: text(),
                },
                "UPSTREAM_MERGE_PROVIDER_FAILURE",
                1,
            ),
            (
                Error::MergeNotRun {
                    tag: text(),
                    source: RunError::TimedOut,
                },
                "UPSTREAM_MERGE_PROVIDER_FAILURE",
                1,
            ),
            (Error::Push(text()), "UPSTREAM_PUSH_PROVIDER_FAILURE", 1),
            (
                Error::Body {
                    tag: text(),
                    source: None,
                },
                "UPSTREAM_BODY_PROVIDER_FAILURE",
                1,
            ),
            (
                Error::PullRequest(text()),
                "UPSTREAM_PULL_REQUEST_PROVIDER_FAILURE",
                1,
            ),
            (broken.into(), "PATTERN_INVALID", 1),
        ]);
    }
}
