mod github;
pub(crate) mod rule;

use std::io::Write;

use feanor_kit::{Coded, Commands, Exit, PatternInvalid, RunError};

use github::GitHub;

const HEADER: &str = "This pull request is not triaged yet. What is left to do:";
const FOOTER: &str = "Only a maintainer can set a label or an assignee: ask in a comment if you cannot. This check runs again on its own when the pull request or its issue changes. The rule is in CONTRIBUTING.md, under Work tracking.";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("ci-pr-policy: {command}: {source}")]
    Run {
        command: String,
        #[source]
        source: RunError,
    },
    #[error("ci-pr-policy: {command} failed: {reason}")]
    GitHub { command: String, reason: String },
    #[error("ci-pr-policy: {command} gave an unexpected answer: {source}")]
    Answer {
        command: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("ci-pr-policy: {0}")]
    Pattern(#[from] PatternInvalid),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Run { .. } | Self::GitHub { .. } => "CI_PR_POLICY_GITHUB_PROVIDER_FAILURE",
            Self::Answer { .. } => "CI_PR_POLICY_GITHUB_INVALID",
            Self::Pattern(error) => error.code(),
        }
    }
}

pub fn check(
    pull_request: u64,
    commands: &dyn Commands,
    out: &mut dyn Write,
) -> Result<Exit, Error> {
    let github = GitHub(commands);
    let pull_request = github.pull_request(pull_request)?;
    if pull_request.author.is_exempt() {
        let _ = writeln!(
            out,
            "Opened by a bot of this repository: nothing to triage."
        );
        return Ok(Exit::Success);
    }

    let missing = rule::missing(&pull_request, &github.open_issues()?)?;
    if missing.is_empty() {
        let _ = writeln!(out, "This pull request and its issue are triaged.");
        return Ok(Exit::Success);
    }

    let _ = writeln!(out, "{HEADER}\n");
    for item in &missing {
        let _ = writeln!(out, "- {item}");
    }
    let _ = writeln!(out, "\n{FOOTER}");
    Ok(Exit::Failure)
}

pub fn rerun(
    issue: u64,
    commands: &dyn Commands,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Error> {
    let github = GitHub(commands);
    let mut exit = Exit::Success;
    for pull_request in github.open_pull_requests()? {
        let closed = rule::closed_issues(&pull_request.author, &pull_request.body)?;
        if !closed.contains(&issue) {
            continue;
        }

        let number = pull_request.number;
        match rerun_policy(&github, &pull_request.head) {
            Ok(done) => {
                let _ = writeln!(out, "#{number}: {done}");
            }
            Err(error) => {
                let _ = writeln!(
                    err,
                    "{error}\n#{number}: its PR policy did not run again. Edit the pull request to start a new run."
                );
                exit = Exit::Failure;
            }
        }
    }
    Ok(exit)
}

fn rerun_policy(github: &GitHub, head: &str) -> Result<&'static str, Error> {
    let Some(run) = github.latest_policy_run(head)? else {
        return Ok("no PR policy run on its last commit yet");
    };
    if run.awaits_approval() {
        return Ok("its PR policy waits for a maintainer to approve the run");
    }

    github.rerun(&run)?;
    Ok("PR policy runs again")
}

pub fn close(sha: &str, commands: &dyn Commands, out: &mut dyn Write) -> Result<Exit, Error> {
    let github = GitHub(commands);
    let merged = github.merged_pull_requests()?;
    let Some(pull_request) = merged.iter().find(|merged| merged.landed_as(sha)) else {
        let _ = writeln!(out, "{sha} is not the merge of a pull request.");
        return Ok(Exit::Success);
    };

    let closed = rule::closed_issues(&pull_request.author, &pull_request.body)?;
    if closed.is_empty() {
        let _ = writeln!(out, "#{} closes no issue.", pull_request.number);
        return Ok(Exit::Success);
    }

    for issue in github.open_issues()? {
        if !closed.contains(&issue.number) {
            continue;
        }
        github.close_issue(issue.number, pull_request.number)?;
        let _ = writeln!(out, "closed #{}", issue.number);
    }
    Ok(Exit::Success)
}

#[cfg(test)]
mod tests {
    use feanor_kit::Answer;
    use feanor_testkit::{Expect, FakeMachine};

    use super::*;

    const SHA: &str = "7aaca09a6a966a6bd9cf8012d0d8cc1c937f36e7";
    const TRIAGED: &str = r#"[{"number":12,"labels":[{"name":"accepted"},{"name":"bug"}],"assignees":[{"login":"alice"}]}]"#;
    const UNTRIAGED: &str = r#"[{"number":12,"labels":[{"name":"bug"}],"assignees":[]}]"#;
    const LINKED: &str = r#"{"author":{"is_bot":false,"login":"alice"},"body":"Closes #12","labels":[{"name":"bug"}],"assignees":[{"login":"alice"}]}"#;

    fn gh(words: &str) -> Expect {
        Expect::starts_with(&format!("gh {words}"))
    }

    fn open_pull_request() -> FakeMachine {
        FakeMachine::new().answer(
            gh("pr list --state open"),
            Answer::ok(
                r#"[{"number":20,"author":{"is_bot":false,"login":"alice"},"body":"Closes #12","headRefOid":"abc"},
                    {"number":21,"author":{"is_bot":false,"login":"alice"},"body":"Closes #13","headRefOid":"def"}]"#,
            ),
        )
    }

    fn run(status: &str, conclusion: &str) -> Answer {
        Answer::ok(&format!(
            r#"[{{"databaseId":7,"number":3,"status":"{status}","conclusion":"{conclusion}"}}]"#
        ))
    }

    fn merged(author: &str) -> FakeMachine {
        FakeMachine::new()
            .answer(
                gh("pr list --state merged"),
                Answer::ok(&format!(
                    r#"[{{"number":19,"author":{{"is_bot":false,"login":"alice"}},"body":"Closes #11","mergeCommit":null}},
                        {{"number":20,"author":{author},"body":"Closes #12, closes #13","mergeCommit":{{"oid":"{SHA}"}}}}]"#
                )),
            )
            .answer(gh("issue list --state open"), Answer::ok(
                r#"[{"number":12,"labels":[],"assignees":[]},{"number":30,"labels":[],"assignees":[]}]"#,
            ))
            .answer(gh("issue close"), Answer::ok(""))
    }

    #[test]
    fn an_untriaged_issue_is_red_then_green_once_triaged() {
        let machine = FakeMachine::new()
            .answer(gh("pr view 20"), Answer::ok(LINKED))
            .answers(
                gh("issue list --state open"),
                [Answer::ok(UNTRIAGED), Answer::ok(TRIAGED)],
            );
        let mut out = Vec::new();

        let before = check(20, &machine, &mut out).unwrap();
        let after = check(20, &machine, &mut out).unwrap();

        assert_eq!((before, after), (Exit::Failure, Exit::Success));
        insta::assert_snapshot!(String::from_utf8(out).unwrap());
    }

    #[test]
    fn a_person_on_the_branch_of_a_bot_is_not_exempt() {
        for branch in [
            "chore/update-flake-lock",
            "release-please--branches--develop",
        ] {
            let machine = FakeMachine::new()
                .answer(
                    gh("pr view 20"),
                    Answer::ok(&format!(
                        r#"{{"author":{{"is_bot":false,"login":"alice"}},"headRefName":"{branch}","body":"","labels":[],"assignees":[]}}"#
                    )),
                )
                .answer(gh("issue list --state open"), Answer::ok("[]"));

            let exit = check(20, &machine, &mut Vec::new()).unwrap();

            assert_eq!(exit, Exit::Failure, "{branch}");
        }
    }

    #[test]
    fn a_github_failure_never_passes() {
        let machine = FakeMachine::new().answer(gh("pr view"), Answer::failed("HTTP 502"));

        let error = check(20, &machine, &mut Vec::new()).unwrap_err();

        assert_eq!(
            error.to_string(),
            "ci-pr-policy: gh pr view failed: HTTP 502"
        );
    }

    #[test]
    fn a_changed_issue_reruns_the_policy_of_its_pull_requests_only() {
        let machine = open_pull_request()
            .answer(gh("run list"), run("completed", "failure"))
            .answer(gh("run rerun"), Answer::ok(""));

        let exit = rerun(12, &machine, &mut Vec::new(), &mut Vec::new()).unwrap();

        assert_eq!(exit, Exit::Success);
        assert_eq!(machine.ran_starting("gh run list").len(), 1);
        assert!(machine.ran_starting("gh run list")[0].contains("--commit abc"));
        assert_eq!(machine.ran_starting("gh run rerun"), ["gh run rerun 7"]);
    }

    #[test]
    fn runs_created_in_the_same_second_rerun_the_last_one() {
        let machine = open_pull_request()
            .answer(
                gh("run list"),
                Answer::ok(
                    r#"[{"databaseId":71,"number":29,"status":"completed","conclusion":"cancelled"},
                        {"databaseId":72,"number":30,"status":"completed","conclusion":"failure"},
                        {"databaseId":70,"number":28,"status":"completed","conclusion":"cancelled"}]"#,
                ),
            )
            .answer(gh("run rerun"), Answer::ok(""));

        rerun(12, &machine, &mut Vec::new(), &mut Vec::new()).unwrap();

        assert!(!machine.ran_starting("gh run list")[0].contains("--limit 1 "));
        assert_eq!(machine.ran_starting("gh run rerun"), ["gh run rerun 72"]);
    }

    #[test]
    fn a_policy_still_running_is_awaited_before_its_rerun() {
        let machine = open_pull_request()
            .answer(gh("run list"), run("in_progress", ""))
            .answer(gh("run watch"), Answer::ok(""))
            .answer(gh("run rerun"), Answer::ok(""));

        rerun(12, &machine, &mut Vec::new(), &mut Vec::new()).unwrap();

        assert_eq!(
            machine.ran()[2..],
            ["gh run watch 7 --interval 10", "gh run rerun 7"]
        );
    }

    #[test]
    fn a_run_a_maintainer_must_approve_is_left_alone() {
        let machine =
            open_pull_request().answer(gh("run list"), run("completed", "action_required"));

        let exit = rerun(12, &machine, &mut Vec::new(), &mut Vec::new()).unwrap();

        assert_eq!(exit, Exit::Success);
        assert_eq!(machine.ran_starting("gh run rerun"), Vec::<String>::new());
    }

    #[test]
    fn a_refused_rerun_fails_and_says_what_to_do() {
        let machine = open_pull_request()
            .answer(gh("run list"), run("completed", "failure"))
            .answer(gh("run rerun"), Answer::failed("created over a month ago"));
        let mut err = Vec::new();

        let exit = rerun(12, &machine, &mut Vec::new(), &mut err).unwrap();

        assert_eq!(exit, Exit::Failure);
        assert_eq!(
            String::from_utf8(err).unwrap(),
            "ci-pr-policy: gh run rerun failed: created over a month ago\n#20: its PR policy did not run again. Edit the pull request to start a new run.\n"
        );
    }

    #[test]
    fn a_merge_closes_the_open_issues_it_names() {
        let machine = merged(r#"{"is_bot":false,"login":"alice"}"#);

        close(SHA, &machine, &mut Vec::new()).unwrap();

        assert_eq!(
            machine.ran_starting("gh issue close"),
            [
                "gh issue close 12 --comment Merged into `develop` by #20: it ships with the next release."
            ]
        );
    }

    #[test]
    fn a_bot_merge_or_a_plain_push_closes_nothing() {
        let bot = merged(r#"{"is_bot":true,"login":"app/dependabot"}"#);
        let push = merged(r#"{"is_bot":false,"login":"alice"}"#);

        close(SHA, &bot, &mut Vec::new()).unwrap();
        close("0000000", &push, &mut Vec::new()).unwrap();

        assert_eq!(bot.ran_starting("gh issue close"), Vec::<String>::new());
        assert_eq!(push.ran_starting("gh issue close"), Vec::<String>::new());
    }
}
