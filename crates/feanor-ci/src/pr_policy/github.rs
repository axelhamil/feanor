use std::time::Duration;

use feanor_kit::{Commands, Invocation};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::Error;
use super::rule::{Author, Issue, PullRequest};

const POLICY_WORKFLOW: &str = "pr-policy.yml";
const LISTED: &str = "1000";
const LIST_LIMIT: u64 = 64 * 1024 * 1024;
const RUN_TIMEOUT: Duration = Duration::from_mins(10);

#[derive(Deserialize)]
pub(super) struct OpenPullRequest {
    pub(super) number: u64,
    pub(super) author: Author,
    pub(super) body: String,
    #[serde(rename = "headRefOid")]
    pub(super) head: String,
}

#[derive(Deserialize)]
struct Commit {
    oid: String,
}

#[derive(Deserialize)]
pub(super) struct MergedPullRequest {
    pub(super) number: u64,
    pub(super) author: Author,
    pub(super) body: String,
    #[serde(rename = "mergeCommit")]
    merge_commit: Option<Commit>,
}

impl MergedPullRequest {
    pub(super) fn landed_as(&self, sha: &str) -> bool {
        self.merge_commit
            .as_ref()
            .is_some_and(|commit| commit.oid == sha)
    }
}

#[derive(Deserialize)]
pub(super) struct PolicyRun {
    #[serde(rename = "databaseId")]
    id: u64,
    number: u64,
    status: String,
    conclusion: String,
}

impl PolicyRun {
    fn is_completed(&self) -> bool {
        self.status == "completed"
    }

    pub(super) fn awaits_approval(&self) -> bool {
        self.conclusion == "action_required"
    }
}

pub(super) struct GitHub<'a>(pub(super) &'a dyn Commands);

impl GitHub<'_> {
    pub(super) fn pull_request(&self, number: u64) -> Result<PullRequest, Error> {
        let number = number.to_string();
        let fields = "assignees,author,body,labels";
        self.read(&["pr", "view", &number, "--json", fields])
    }

    pub(super) fn open_issues(&self) -> Result<Vec<Issue>, Error> {
        self.list("issue", "open", "assignees,labels,number")
    }

    pub(super) fn open_pull_requests(&self) -> Result<Vec<OpenPullRequest>, Error> {
        self.list("pr", "open", "author,body,headRefOid,number")
    }

    pub(super) fn merged_pull_requests(&self) -> Result<Vec<MergedPullRequest>, Error> {
        self.list("pr", "merged", "author,body,mergeCommit,number")
    }

    pub(super) fn latest_policy_run(&self, head: &str) -> Result<Option<PolicyRun>, Error> {
        let runs: Vec<PolicyRun> = self.read(&[
            "run",
            "list",
            "--workflow",
            POLICY_WORKFLOW,
            "--event",
            "pull_request",
            "--commit",
            head,
            "--limit",
            LISTED,
            "--json",
            "conclusion,databaseId,number,status",
        ])?;
        Ok(runs.into_iter().max_by_key(|run| run.number))
    }

    pub(super) fn rerun(&self, run: &PolicyRun) -> Result<(), Error> {
        let id = run.id.to_string();
        if !run.is_completed() {
            let watch = Invocation::new("gh", &["run", "watch", &id, "--interval", "10"])
                .timeout(RUN_TIMEOUT)
                .discard_output();
            let _ = self.0.run(&watch);
        }
        self.call(&["run", "rerun", &id]).map(|_| ())
    }

    pub(super) fn close_issue(&self, issue: u64, pull_request: u64) -> Result<(), Error> {
        let issue = issue.to_string();
        let comment =
            format!("Merged into `develop` by #{pull_request}: it ships with the next release.");
        self.call(&["issue", "close", &issue, "--comment", &comment])
            .map(|_| ())
    }

    fn list<T: DeserializeOwned>(
        &self,
        kind: &str,
        state: &str,
        fields: &str,
    ) -> Result<Vec<T>, Error> {
        self.read(&[
            kind, "list", "--state", state, "--limit", LISTED, "--json", fields,
        ])
    }

    fn read<T: DeserializeOwned>(&self, args: &[&str]) -> Result<T, Error> {
        serde_json::from_str(&self.call(args)?).map_err(|source| Error::Answer {
            command: name(args),
            source,
        })
    }

    fn call(&self, args: &[&str]) -> Result<String, Error> {
        let answer = self
            .0
            .run(&Invocation::new("gh", args).output_limit(LIST_LIMIT))
            .map_err(|source| Error::Run {
                command: name(args),
                source,
            })?;
        if !answer.succeeded() {
            return Err(Error::GitHub {
                command: name(args),
                reason: answer.stderr.trim().to_owned(),
            });
        }
        Ok(answer.stdout)
    }
}

fn name(args: &[&str]) -> String {
    let words: Vec<&str> = args.iter().take(2).copied().collect();
    format!("gh {}", words.join(" "))
}
