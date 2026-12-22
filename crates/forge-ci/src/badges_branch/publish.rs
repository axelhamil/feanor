#![expect(clippy::disallowed_methods)]

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use forge_kit::{Coded, Commands, Git, Invocation};

use super::{BRANCH, Fetched, GIT_TIMEOUT, fetch_branch};
use crate::results::json_files;

const ATTEMPTS: u32 = 3;
const BOT_NAME: &str = "user.name=github-actions[bot]";
const BOT_EMAIL: &str = "user.email=41898282+github-actions[bot]@users.noreply.github.com";
const MESSAGE: &str = "chore: update the badges";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Published {
    Unchanged,
    Pushed(Vec<String>),
}

impl Published {
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Unchanged => "the badges did not change".to_owned(),
            Self::Pushed(names) => format!("published {}", names.join(" ")),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PublishError {
    #[error("{} does not exist", .0.display())]
    NoDir(PathBuf),
    #[error("{} holds no badge", .0.display())]
    NoBadges(PathBuf),
    #[error("the {BRANCH} branch of origin could not be fetched")]
    Fetch,
    #[error("{0} failed")]
    Git(String),
    #[error("cannot {action}: {source}")]
    Io {
        action: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("the badges could not be published")]
    Rejected,
}

impl Coded for PublishError {
    fn code(&self) -> &'static str {
        match self {
            Self::NoDir(_) => "CI_BADGES_DIR_NOT_FOUND",
            Self::NoBadges(_) => "CI_BADGES_NOT_FOUND",
            Self::Fetch => "CI_BADGES_FETCH_PROVIDER_FAILURE",
            Self::Git(_) => "CI_BADGES_GIT_PROVIDER_FAILURE",
            Self::Io { .. } => "CI_BADGES_FILES_PROVIDER_FAILURE",
            Self::Rejected => "CI_BADGES_PUSH_REFUSED",
        }
    }
}

fn io_error(action: &'static str) -> impl FnOnce(io::Error) -> PublishError {
    move |source| PublishError::Io { action, source }
}

struct Badges {
    files: Vec<PathBuf>,
}

impl Badges {
    fn of(dir: &Path) -> Result<Self, PublishError> {
        if !dir.is_dir() {
            return Err(PublishError::NoDir(dir.to_path_buf()));
        }

        let dir = fs::canonicalize(dir).map_err(io_error("resolve the badges dir"))?;
        let files = json_files(&dir);
        if files.is_empty() {
            return Err(PublishError::NoBadges(dir));
        }
        Ok(Self { files })
    }

    fn names(&self) -> Vec<String> {
        self.files
            .iter()
            .filter_map(|badge| Some(badge.file_name()?.to_string_lossy().into_owned()))
            .collect()
    }

    fn copy_to(&self, checkout: &Path) -> Result<(), PublishError> {
        for badge in &self.files {
            let Some(name) = badge.file_name() else {
                continue;
            };
            fs::copy(badge, checkout.join(name)).map_err(io_error("copy the badges"))?;
        }
        Ok(())
    }
}

struct Worktree<'a> {
    repo: Git<'a>,
    inside: Git<'a>,
    path: PathBuf,
}

impl<'a> Worktree<'a> {
    fn new(commands: &'a dyn Commands, repo: &str, path: PathBuf) -> Self {
        Self {
            repo: Git::new(commands, repo),
            inside: Git::new(commands, &path.display().to_string()),
            path,
        }
    }

    fn check_out(&self) -> Result<(), PublishError> {
        self.remove();
        match fetch_branch(&self.repo) {
            Fetched::Branch => self.add("FETCH_HEAD"),
            Fetched::NoBranch => {
                self.add("HEAD")?;
                succeed(&self.inside, &["checkout", "-q", "--orphan", BRANCH])?;
                succeed(&self.inside, &["rm", "-q", "-r", "-f", "."])
            }
            Fetched::Failed => Err(PublishError::Fetch),
        }
    }

    fn add(&self, start: &str) -> Result<(), PublishError> {
        let path = self.path.display().to_string();
        succeed(
            &self.repo,
            &["worktree", "add", "-q", "--detach", &path, start],
        )
    }

    fn stage(&self) -> Result<(), PublishError> {
        succeed(&self.inside, &["add", "-A"])
    }

    fn is_unchanged(&self) -> bool {
        self.inside
            .quiet(&["diff", "--cached", "--quiet"])
            .is_ok_and(|answer| answer.succeeded())
    }

    fn commit(&self) -> Result<(), PublishError> {
        succeed(
            &self.inside,
            &[
                "-c", BOT_NAME, "-c", BOT_EMAIL, "commit", "-q", "-m", MESSAGE,
            ],
        )
    }

    fn push(&self) -> bool {
        let target = format!("HEAD:refs/heads/{BRANCH}");
        let push: Invocation = self
            .inside
            .invocation(&["push", "-q", "origin", &target])
            .timeout(GIT_TIMEOUT)
            .loud();
        self.inside
            .run(&push)
            .is_ok_and(|pushed| pushed.succeeded())
    }

    fn remove(&self) {
        let path = self.path.display().to_string();
        let _ = self.repo.quiet(&["worktree", "remove", "--force", &path]);
    }
}

impl Drop for Worktree<'_> {
    fn drop(&mut self) {
        self.remove();
    }
}

fn succeed(git: &Git, args: &[&str]) -> Result<(), PublishError> {
    if git.loud(args).is_ok_and(|answer| answer.succeeded()) {
        return Ok(());
    }
    Err(PublishError::Git(git.invocation(args).command_line()))
}

pub fn publish(
    commands: &dyn Commands,
    repo: &str,
    dir: &Path,
    err: &mut dyn Write,
) -> Result<Published, PublishError> {
    let badges = Badges::of(dir)?;
    let work = tempfile::tempdir().map_err(io_error("create a temporary directory"))?;
    let worktree = Worktree::new(commands, repo, work.path().join("badges"));

    for attempt in 1..=ATTEMPTS {
        worktree.check_out()?;
        badges.copy_to(&worktree.path)?;
        worktree.stage()?;
        if worktree.is_unchanged() {
            return Ok(Published::Unchanged);
        }

        worktree.commit()?;
        if worktree.push() {
            return Ok(Published::Pushed(badges.names()));
        }

        let _ = writeln!(
            err,
            "ci-badges: push {attempt} was rejected, retrying on the new {BRANCH} branch"
        );
    }

    Err(PublishError::Rejected)
}

#[cfg(test)]
mod tests {
    use forge_testkit::FakeMachine;

    use super::*;
    use crate::badges_branch::read;

    #[test]
    fn publishing_a_missing_dir_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("badges");
        let error = publish(&FakeMachine::new(), ".", &missing, &mut Vec::new()).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("{} does not exist", missing.display())
        );
    }

    #[test]
    fn the_published_message_lists_the_badges() {
        assert_eq!(
            Published::Pushed(vec!["checks.json".to_owned(), "hosts.json".to_owned()]).message(),
            "published checks.json hosts.json"
        );
        assert_eq!(Published::Unchanged.message(), "the badges did not change");
    }

    fn git(dir: &Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    #[test]
    fn publish_creates_the_branch_then_updates_it_and_keeps_the_other_badges() {
        let root = tempfile::tempdir().unwrap();
        let origin = root.path().join("origin.git");
        let clone = root.path().join("clone");
        let out = root.path().join("out");
        fs::create_dir_all(&origin).unwrap();
        fs::create_dir_all(&out).unwrap();
        git(&origin, &["init", "-q", "--bare"]);
        git(
            root.path(),
            &["clone", "-q", origin.to_str().unwrap(), "clone"],
        );
        fs::write(clone.join("README.md"), "flake\n").unwrap();
        git(&clone, &["add", "README.md"]);
        git(
            &clone,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "-m",
                "init",
            ],
        );
        let repo = clone.to_str().unwrap();
        let machine = forge_kit::Machine::new(None);

        fs::write(out.join("checks.json"), "{}\n").unwrap();
        fs::write(out.join("reproducibility.json"), "{}\n").unwrap();
        let first = publish(&machine, repo, &out, &mut Vec::new()).unwrap();
        assert_eq!(
            first,
            Published::Pushed(vec![
                "checks.json".to_owned(),
                "reproducibility.json".to_owned()
            ])
        );

        fs::remove_file(out.join("reproducibility.json")).unwrap();
        assert_eq!(
            publish(&machine, repo, &out, &mut Vec::new()).unwrap(),
            Published::Unchanged
        );

        fs::write(out.join("checks.json"), "{\"message\":\"1/1 passing\"}\n").unwrap();
        publish(&machine, repo, &out, &mut Vec::new()).unwrap();
        assert_eq!(
            read(&machine, repo, "reproducibility.json").unwrap(),
            "{}\n"
        );
        assert_eq!(
            read(&machine, repo, "checks.json").unwrap(),
            "{\"message\":\"1/1 passing\"}\n"
        );
        assert_eq!(
            read(&machine, repo, "hosts.json")
                .unwrap_err()
                .exit()
                .code(),
            3
        );
    }
}
