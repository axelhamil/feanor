mod error;
pub mod remote;
mod revision;

pub use error::GitError;
pub use revision::{Revision, RevisionInvalid};

use std::time::Duration;

use crate::invocation::Invocation;
use crate::ports::accounts::Owner;
use crate::ports::commands::{Answer, Commands};
use crate::process::run_error::RunError;

#[derive(Clone)]
pub struct Git<'a> {
    commands: &'a dyn Commands,
    repo: String,
    env: Vec<(String, String)>,
    run_as: Option<Owner>,
}

impl<'a> Git<'a> {
    #[must_use]
    pub fn new(commands: &'a dyn Commands, repo: &str) -> Self {
        Self {
            commands,
            repo: repo.to_owned(),
            env: Vec::new(),
            run_as: None,
        }
    }

    #[must_use]
    pub fn repo(&self) -> &str {
        &self.repo
    }

    #[must_use]
    pub fn run_as(mut self, owner: Owner) -> Self {
        self.run_as = Some(owner);
        self
    }

    #[must_use]
    pub fn with_env(&self, name: &str, value: &str) -> Self {
        let mut git = self.clone();
        git.env.push((name.to_owned(), value.to_owned()));
        git
    }

    #[must_use]
    pub fn invocation(&self, args: &[&str]) -> Invocation {
        let mut invocation = Invocation::new("git", &["-C", &self.repo]);
        invocation
            .args
            .extend(args.iter().map(|&arg| arg.to_owned()));
        invocation.env.clone_from(&self.env);
        invocation.run_as = self.run_as;
        invocation
    }

    pub fn run(&self, invocation: &Invocation) -> Result<Answer, RunError> {
        self.commands.run(invocation)
    }

    pub fn quiet(&self, args: &[&str]) -> Result<Answer, RunError> {
        self.run(&self.invocation(args))
    }

    pub fn loud(&self, args: &[&str]) -> Result<Answer, RunError> {
        self.run(&self.invocation(args).loud())
    }

    pub fn attached(&self, args: &[&str]) -> Result<Answer, RunError> {
        self.run(&self.invocation(args).attached())
    }

    pub fn fetch(&self, args: &[&str], timeout: Duration) -> Result<Answer, RunError> {
        let args: Vec<&str> = std::iter::once("fetch")
            .chain(args.iter().copied())
            .collect();
        self.run(&self.invocation(&args).timeout(timeout).loud())
    }

    pub fn remote(&self, args: &[&str], timeout: Duration) -> Result<Answer, RunError> {
        self.run(&Invocation::new("git", args).timeout(timeout).loud())
    }

    pub fn resolve(&self, name: &str) -> Result<Option<Revision>, GitError> {
        let action = "resolve a revision";
        let answer = self
            .quiet(&["rev-parse", "--verify", "-q", name])
            .map_err(|source| GitError::Run { action, source })?;
        if answer.code == Some(1) {
            return Ok(None);
        }
        match answer.line().parse() {
            Ok(revision) if answer.succeeded() => Ok(Some(revision)),
            _ => Err(GitError::Refused { action, answer }),
        }
    }

    pub fn is_ancestor(
        &self,
        ancestor: &Revision,
        descendant: &Revision,
    ) -> Result<bool, GitError> {
        let action = "compare two commits";
        let answer = self
            .quiet(&[
                "merge-base",
                "--is-ancestor",
                ancestor.as_str(),
                descendant.as_str(),
            ])
            .map_err(|source| GitError::Run { action, source })?;
        match answer.code {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(GitError::Refused { action, answer }),
        }
    }
}
