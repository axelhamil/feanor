#![expect(clippy::disallowed_methods)]

mod decision;
mod promoter;
mod signing;

use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;

use forge_kit::{Coded, Exit, Git, Machine};
use serde::de::DeserializeOwned;

use crate::badges_branch::GIT_TIMEOUT;
use crate::model::{HostChecks, PlannedJob, SkippedJob, env_json, statuses};
use crate::results::check_results;
use decision::{Decision, decide};
use promoter::{Promoter, short};
use signing::Signing;

const USAGE: &str = "usage: ci-promote <results-dir> <sha>";
const UNSIGNED: &str = "unsigned: DEPLOY_SIGNING_KEY is not set, so deploy branches point to main's own commits, which hosts with update.signers refuse";
const DEPLOY_REFS: &str = "+refs/heads/deploy/*:refs/remotes/origin/deploy/*";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("ci-promote: {0} must hold the {0} JSON of ci-plan")]
    Environment(&'static str),
    #[error("ci-promote: cannot write DEPLOY_SIGNING_KEY: {0}")]
    SigningKey(#[source] io::Error),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Usage => "CI_PROMOTE_USAGE",
            Self::Environment(_) => "CI_PROMOTE_ENVIRONMENT_USAGE",
            Self::SigningKey(_) => "CI_PROMOTE_SIGNING_KEY_PROVIDER_FAILURE",
        }
    }
}

struct Inputs {
    hosts: HostChecks,
    planned: Vec<PlannedJob>,
    skipped: Vec<SkippedJob>,
}

impl Inputs {
    fn from_env() -> Result<Self, Error> {
        Ok(Self {
            hosts: required("HOST_CHECKS")?,
            planned: required("PLANNED")?,
            skipped: required("SKIPPED")?,
        })
    }

    fn decisions(&self, results: &Path, err: &mut dyn Write) -> Vec<(String, Decision)> {
        let loaded = check_results(results);
        for unreadable in &loaded.unreadable {
            let _ = writeln!(
                err,
                "ci-promote: {} is not a result: {}",
                unreadable.path.display(),
                unreadable.error
            );
        }
        let statuses = statuses(&self.planned, &self.skipped, &loaded.values);
        decide(&self.hosts, &statuses)
    }
}

fn required<T: DeserializeOwned>(name: &'static str) -> Result<T, Error> {
    env_json(name).ok_or(Error::Environment(name))
}

fn is_set(name: &str) -> bool {
    env::var_os(name).is_some_and(|value| !value.is_empty())
}

fn signing(machine: &Machine, git: &Git) -> Result<Option<Signing>, Error> {
    env::var_os("DEPLOY_SIGNING_KEY")
        .filter(|key| !key.is_empty())
        .map(|key| Signing::new(machine, git, &key))
        .transpose()
        .map_err(Error::SigningKey)
}

pub fn run(
    args: &[OsString],
    machine: &Machine,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    let [results, sha] = args else {
        return Err(Error::Usage);
    };

    let git = Git::new(machine, ".");
    let commit = format!("{}^{{commit}}", sha.to_string_lossy());
    let resolved = git
        .loud(&["rev-parse", "--verify", &commit])
        .unwrap_or_default();
    if !resolved.succeeded() {
        return Ok(Exit::Child(resolved.exit_code()));
    }

    let decisions = Inputs::from_env()?.decisions(Path::new(results), err);
    let fetched = git
        .fetch(&["-q", "--prune", "origin", DEPLOY_REFS], GIT_TIMEOUT)
        .unwrap_or_default();
    if !fetched.succeeded() {
        return Ok(Exit::Child(fetched.exit_code()));
    }

    let signing = signing(machine, &git)?;
    if signing.is_none() {
        let _ = writeln!(out, "{UNSIGNED}");
    }

    let sha = resolved.line().to_owned();
    let promoter = Promoter {
        git: &git,
        short: short(&git, &sha),
        sha,
        signing: signing.as_ref(),
        annotate: is_set("GITHUB_ACTIONS"),
    };
    Ok(promote_all(&promoter, &decisions, out))
}

fn promote_all(promoter: &Promoter, decisions: &[(String, Decision)], out: &mut dyn Write) -> Exit {
    let mut exit = Exit::Success;
    for (host, decision) in decisions {
        if let Decision::Kept(kept) = decision {
            let _ = writeln!(out, "deploy/{host} kept: {kept}");
            continue;
        }

        if let Err(refusal) = promoter.promote(host, out) {
            exit = Exit::Failure;
            let _ = writeln!(out, "deploy/{host} refused: {refusal}");
        }
    }
    exit
}
