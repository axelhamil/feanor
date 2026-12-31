use feanor_kit::{Coded, Commands, Exit, Git};

use super::{BRANCH, Fetched, fetch_branch};

const MISSING: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReadError {
    #[error("the {BRANCH} branch has no {0}")]
    NoFile(String),
    #[error("origin has no {BRANCH} branch yet")]
    NoBranch,
    #[error(
        "the {BRANCH} branch of origin could not be fetched; a private repository needs a checkout that keeps its credentials"
    )]
    Fetch,
}

impl Coded for ReadError {
    fn code(&self) -> &'static str {
        match self {
            Self::NoFile(_) => "CI_BADGES_FILE_NOT_FOUND",
            Self::NoBranch => "CI_BADGES_BRANCH_NOT_FOUND",
            Self::Fetch => "CI_BADGES_FETCH_PROVIDER_FAILURE",
        }
    }

    fn exit(&self) -> Exit {
        match self {
            Self::NoFile(_) | Self::NoBranch => Exit::Stated(MISSING),
            Self::Fetch => Exit::of_code(self.code()),
        }
    }
}

pub fn read(commands: &dyn Commands, repo: &str, file: &str) -> Result<String, ReadError> {
    let git = Git::new(commands, repo);
    match fetch_branch(&git) {
        Fetched::Branch => {}
        Fetched::NoBranch => return Err(ReadError::NoBranch),
        Fetched::Failed => return Err(ReadError::Fetch),
    }

    let shown = git
        .quiet(&["show", &format!("FETCH_HEAD:{file}")])
        .unwrap_or_default();
    if !shown.succeeded() {
        return Err(ReadError::NoFile(file.to_owned()));
    }
    Ok(shown.stdout)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use feanor_kit::{Answer, Invocation, RunError};

    use super::*;

    struct Remote {
        listed: i32,
        fetch: bool,
        show: Answer,
        calls: RefCell<Vec<String>>,
    }

    impl Remote {
        fn new(listed: i32) -> Self {
            Self {
                listed,
                fetch: true,
                show: Answer::ok("{\"tree\":null}\n"),
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Commands for Remote {
        fn run(&self, invocation: &Invocation) -> Result<Answer, RunError> {
            let line = invocation.command_line();
            self.calls.borrow_mut().push(line.clone());
            Ok(match line.as_str() {
                "git -C . ls-remote --exit-code origin refs/heads/badges" => {
                    Answer::exited(self.listed)
                }
                "git -C . fetch -q --depth 1 origin badges" if self.fetch => Answer::ok(""),
                "git -C . show FETCH_HEAD:flaky.json" => self.show.clone(),
                _ => Answer::failed("fatal: unexpected"),
            })
        }
    }

    #[test]
    fn a_file_of_the_fetched_branch_is_read() {
        let remote = Remote::new(0);
        assert_eq!(
            read(&remote, ".", "flaky.json").unwrap(),
            "{\"tree\":null}\n"
        );
        assert_eq!(
            *remote.calls.borrow(),
            [
                "git -C . ls-remote --exit-code origin refs/heads/badges",
                "git -C . fetch -q --depth 1 origin badges",
                "git -C . show FETCH_HEAD:flaky.json",
            ]
        );
    }

    #[test]
    fn a_missing_file_or_branch_exits_3() {
        let remote = Remote {
            show: Answer::failed("fatal: path 'flaky.json' does not exist"),
            ..Remote::new(0)
        };
        let error = read(&remote, ".", "flaky.json").unwrap_err();
        assert_eq!(error, ReadError::NoFile("flaky.json".to_owned()));
        assert_eq!(error.exit().code(), 3);
        assert_eq!(error.to_string(), "the badges branch has no flaky.json");

        let error = read(&Remote::new(2), ".", "flaky.json").unwrap_err();
        assert_eq!(error, ReadError::NoBranch);
        assert_eq!(error.exit().code(), 3);
        assert_eq!(error.to_string(), "origin has no badges branch yet");
    }

    #[test]
    fn a_remote_that_cannot_be_listed_or_fetched_exits_1() {
        for remote in [
            Remote::new(128),
            Remote {
                fetch: false,
                ..Remote::new(0)
            },
        ] {
            let error = read(&remote, ".", "flaky.json").unwrap_err();
            assert_eq!(error, ReadError::Fetch);
            assert_eq!(error.exit().code(), 1);
        }
    }
}
