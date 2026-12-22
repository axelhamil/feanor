use std::io::Write;

use forge_kit::{Answer, Git, RunError};

use super::signing::Signing;
use crate::badges_branch::GIT_TIMEOUT;

#[derive(Debug, thiserror::Error)]
pub(super) enum Refusal {
    #[error("not a fast-forward")]
    NotAFastForward,
    #[error(
        "DEPLOY_SIGNING_KEY cannot sign, it must hold an OpenSSH private key without a passphrase"
    )]
    CannotSign,
    #[error(transparent)]
    Push(#[from] RunError),
    #[error("{0}")]
    Rejected(String),
}

pub(super) fn short(git: &Git, commit: &str) -> String {
    git.quiet(&["rev-parse", "--short", commit])
        .unwrap_or_default()
        .line()
        .to_owned()
}

fn subject_prefix(host: &str) -> String {
    format!("deploy {host}: checks passed for ")
}

pub(super) fn is_promotion(git: &Git, host: &str, commit: &str) -> bool {
    git.quiet(&["log", "-1", "--format=%s", commit])
        .unwrap_or_default()
        .line()
        .starts_with(&subject_prefix(host))
}

pub(super) struct Promoter<'a> {
    pub(super) git: &'a Git<'a>,
    pub(super) sha: String,
    pub(super) short: String,
    pub(super) signing: Option<&'a Signing>,
    pub(super) annotate: bool,
}

impl Promoter<'_> {
    pub(super) fn promote(&self, host: &str, out: &mut dyn Write) -> Result<(), Refusal> {
        let tip = self
            .git
            .quiet(&[
                "rev-parse",
                "-q",
                "--verify",
                &format!("refs/remotes/origin/deploy/{host}"),
            ])
            .unwrap_or_default()
            .line()
            .to_owned();
        let tip = Some(tip).filter(|tip| !tip.is_empty());
        match self.signing {
            None => self.promote_unsigned(host, tip.as_deref(), out),
            Some(signing) => self.promote_signed(signing, host, tip.as_deref(), out),
        }
    }

    fn is_ancestor(&self, ancestor: &str, descendant: &str) -> bool {
        self.git.is_ancestor(ancestor, descendant).unwrap_or(false)
    }

    fn already(&self, host: &str, out: &mut dyn Write) {
        let _ = writeln!(out, "deploy/{host} already at or past {}", self.short);
    }

    fn warn(&self, message: &str, out: &mut dyn Write) {
        let _ = writeln!(out, "{message}");
        if self.annotate {
            let _ = writeln!(out, "::warning::{message}");
        }
    }

    fn promote_unsigned(
        &self,
        host: &str,
        tip: Option<&str>,
        out: &mut dyn Write,
    ) -> Result<(), Refusal> {
        if tip.is_some_and(|tip| self.is_ancestor(&self.sha, tip)) {
            self.already(host, out);
            return Ok(());
        }

        self.push(host, &self.sha, None)?;
        let _ = writeln!(out, "deploy/{host} -> {}", self.short);
        Ok(())
    }

    fn promote_signed(
        &self,
        signing: &Signing,
        host: &str,
        tip: Option<&str>,
        out: &mut dyn Write,
    ) -> Result<(), Refusal> {
        let previous = tip.filter(|tip| signing.verified(self.git, host, tip));
        let replaced = tip.filter(|_| previous.is_none());
        if let Some(tip) = replaced {
            self.warn(
                &format!(
                    "deploy/{host} warning: its tip {} is not a promotion signed by DEPLOY_SIGNING_KEY, so the promotion replaces it instead of building on it",
                    short(self.git, tip)
                ),
                out,
            );
        }
        if let Some(previous) = previous {
            let carried = self.carried(host, previous);
            if self.is_ancestor(&self.sha, &carried) {
                self.already(host, out);
                return Ok(());
            }
            if !self.is_ancestor(&carried, &self.sha) {
                return Err(Refusal::NotAFastForward);
            }
        }

        let target = self
            .promotion(signing, host, previous)
            .ok_or(Refusal::CannotSign)?;
        self.push(host, &target, replaced)?;
        let _ = writeln!(
            out,
            "deploy/{host} -> {}, signed as {}",
            self.short,
            short(self.git, &target)
        );
        Ok(())
    }

    fn carried(&self, host: &str, commit: &str) -> String {
        if !is_promotion(self.git, host, commit) {
            return commit.to_owned();
        }

        let parents = self
            .git
            .quiet(&["rev-list", "--parents", "-n", "1", commit])
            .unwrap_or_default();
        parents
            .line()
            .split_whitespace()
            .next_back()
            .unwrap_or(commit)
            .to_owned()
    }

    fn promotion(&self, signing: &Signing, host: &str, previous: Option<&str>) -> Option<String> {
        let mut args: Vec<String> = signing.config().to_vec();
        args.extend(["commit-tree".to_owned(), "-S".to_owned()]);
        if let Some(previous) = previous.filter(|previous| !self.is_ancestor(previous, &self.sha)) {
            args.extend(["-p".to_owned(), previous.to_owned()]);
        }
        args.extend([
            "-p".to_owned(),
            self.sha.clone(),
            "-m".to_owned(),
            format!("{}{}", subject_prefix(host), self.short),
            format!("{}^{{tree}}", self.sha),
        ]);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.git
            .quiet(&args)
            .ok()
            .filter(Answer::succeeded)
            .map(|created| created.line().to_owned())
            .filter(|target| !target.is_empty())
    }

    fn push(&self, host: &str, target: &str, lease: Option<&str>) -> Result<(), Refusal> {
        let lease = lease.map(|tip| format!("--force-with-lease=refs/heads/deploy/{host}:{tip}"));
        let refspec = format!("{target}:refs/heads/deploy/{host}");
        let mut args = vec!["push", "--porcelain"];
        args.extend(lease.as_deref());
        args.extend(["origin", &refspec]);
        let pushed = self
            .git
            .run(&self.git.invocation(&args).timeout(GIT_TIMEOUT))?;
        if pushed.succeeded() {
            return Ok(());
        }
        Err(refusal(&pushed))
    }
}

fn refusal(pushed: &Answer) -> Refusal {
    let output = pushed.output();
    let reason = output
        .lines()
        .find(|line| line.starts_with('!'))
        .and_then(|line| line.split('\t').nth(2))
        .unwrap_or_default();
    if ["non-fast-forward", "fetch first", "stale info"]
        .iter()
        .any(|cause| reason.contains(cause))
    {
        return Refusal::NotAFastForward;
    }
    if !reason.is_empty() {
        return Refusal::Rejected(reason.to_owned());
    }

    let last = output
        .lines()
        .rfind(|line| *line != "Done")
        .unwrap_or_default();
    Refusal::Rejected(last.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(stdout: &str, stderr: &str) -> Answer {
        Answer {
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
            ..Answer::failed("")
        }
    }

    #[test]
    fn a_rejected_ref_gives_its_summary_and_a_stale_lease_is_not_a_fast_forward() {
        let rejected = answer(
            "To ../origin.git\n!\tabc:refs/heads/deploy/x\t[remote rejected] (pre-receive hook declined)\nDone\n",
            "error: failed to push some refs\n",
        );
        assert_eq!(
            refusal(&rejected).to_string(),
            "[remote rejected] (pre-receive hook declined)"
        );
        for summary in [
            "[rejected] (non-fast-forward)",
            "[rejected] (fetch first)",
            "[rejected] (stale info)",
        ] {
            let stale = answer(&format!("!\ta:b\t{summary}\nDone\n"), "");
            assert_eq!(
                refusal(&stale).to_string(),
                "not a fast-forward",
                "{summary}"
            );
        }
    }

    #[test]
    fn without_a_rejected_ref_the_last_line_but_done_is_the_reason() {
        let unreachable = answer(
            "",
            "fatal: '../gone.git' does not appear to be a git repository\nDone\n",
        );
        assert_eq!(
            refusal(&unreachable).to_string(),
            "fatal: '../gone.git' does not appear to be a git repository"
        );
    }
}
