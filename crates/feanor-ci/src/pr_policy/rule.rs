use std::fmt;

use feanor_kit::{Pattern, PatternInvalid};
use serde::Deserialize;

pub(crate) static CLOSING_KEYWORD: Pattern =
    Pattern::new(r"(?i)\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?):?\s+#(\d+)\b");

const EXEMPT_BOTS: &[&str] = &["app/axelhamil-bot", "app/dependabot"];
const TYPE_LABELS: &[&str] = &["bug", "enhancement", "documentation", "maintenance"];
const ACCEPTED: &str = "accepted";

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Author {
    pub(super) is_bot: bool,
    pub(super) login: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Label {
    pub(super) name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Assignee {}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct PullRequest {
    pub(super) author: Author,
    pub(super) body: String,
    pub(super) labels: Vec<Label>,
    pub(super) assignees: Vec<Assignee>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Issue {
    pub(super) number: u64,
    pub(super) labels: Vec<Label>,
    pub(super) assignees: Vec<Assignee>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Missing {
    PullRequestType,
    PullRequestAssignee,
    Link,
    OpenIssue(u64),
    IssueAccepted(u64),
    IssueType(u64),
    IssueAssignee(u64),
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let types = TYPE_LABELS
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>()
            .join(", ");
        match self {
            Self::PullRequestType => write!(f, "Add one type label to this pull request: {types}."),
            Self::PullRequestAssignee => write!(f, "Assign this pull request to someone."),
            Self::Link => write!(
                f,
                "Write `Closes #N` in the description of this pull request, N being the open issue it settles. Open that issue first if there is none."
            ),
            Self::OpenIssue(number) => write!(
                f,
                "#{number} is not an open issue of this repository: reopen it, or write `Closes #N` with an open one."
            ),
            Self::IssueAccepted(number) => write!(
                f,
                "Issue #{number} is not accepted yet: a maintainer adds the `{ACCEPTED}` label."
            ),
            Self::IssueType(number) => {
                write!(f, "Add one type label to issue #{number}: {types}.")
            }
            Self::IssueAssignee(number) => write!(f, "Assign issue #{number} to someone."),
        }
    }
}

impl Author {
    pub(super) fn is_exempt(&self) -> bool {
        self.is_bot && EXEMPT_BOTS.contains(&self.login.as_str())
    }
}

pub(super) fn closed_issues(author: &Author, body: &str) -> Result<Vec<u64>, PatternInvalid> {
    if author.is_exempt() {
        return Ok(Vec::new());
    }

    let text = without_comments(body);
    let mut numbers: Vec<u64> = CLOSING_KEYWORD
        .captures_iter(&text)?
        .filter_map(|captures| captures.get(1)?.as_str().parse().ok())
        .collect();
    numbers.sort_unstable();
    numbers.dedup();
    Ok(numbers)
}

pub(super) fn missing(
    pull_request: &PullRequest,
    open_issues: &[Issue],
) -> Result<Vec<Missing>, PatternInvalid> {
    if pull_request.author.is_exempt() {
        return Ok(Vec::new());
    }

    let mut missing = Vec::new();
    if !has_type(&pull_request.labels) {
        missing.push(Missing::PullRequestType);
    }
    if pull_request.assignees.is_empty() {
        missing.push(Missing::PullRequestAssignee);
    }

    let linked = closed_issues(&pull_request.author, &pull_request.body)?;
    missing.extend(missing_from_issues(&linked, open_issues));
    Ok(missing)
}

fn missing_from_issues(linked: &[u64], open_issues: &[Issue]) -> Vec<Missing> {
    if linked.is_empty() {
        return vec![Missing::Link];
    }

    let open: Vec<&Issue> = open_issues
        .iter()
        .filter(|issue| linked.contains(&issue.number))
        .collect();
    if open.is_empty() {
        return linked.iter().copied().map(Missing::OpenIssue).collect();
    }
    open.into_iter().flat_map(missing_from_issue).collect()
}

fn missing_from_issue(issue: &Issue) -> Vec<Missing> {
    let mut missing = Vec::new();
    if !issue.labels.iter().any(|label| label.name == ACCEPTED) {
        missing.push(Missing::IssueAccepted(issue.number));
    }
    if !has_type(&issue.labels) {
        missing.push(Missing::IssueType(issue.number));
    }
    if issue.assignees.is_empty() {
        missing.push(Missing::IssueAssignee(issue.number));
    }
    missing
}

fn has_type(labels: &[Label]) -> bool {
    labels
        .iter()
        .any(|label| TYPE_LABELS.contains(&label.name.as_str()))
}

fn without_comments(body: &str) -> String {
    let mut kept = String::new();
    let mut rest = body;
    while let Some((before, comment)) = rest.split_once("<!--") {
        kept.push_str(before);
        kept.push(' ');
        rest = comment.split_once("-->").map_or("", |(_, after)| after);
    }
    kept.push_str(rest);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn author(login: &str, is_bot: bool) -> Author {
        Author {
            is_bot,
            login: login.to_owned(),
        }
    }

    fn labels(names: &[&str]) -> Vec<Label> {
        names
            .iter()
            .map(|&name| Label {
                name: name.to_owned(),
            })
            .collect()
    }

    fn triaged_pull_request() -> PullRequest {
        PullRequest {
            author: author("alice", false),
            body: "Closes #12".to_owned(),
            labels: labels(&["bug"]),
            assignees: vec![Assignee {}],
        }
    }

    fn triaged_issue(number: u64) -> Issue {
        Issue {
            number,
            labels: labels(&["accepted", "bug"]),
            assignees: vec![Assignee {}],
        }
    }

    fn unready(pull_request: &PullRequest, issues: &[Issue]) -> Vec<Missing> {
        missing(pull_request, issues).unwrap()
    }

    #[test]
    fn a_triaged_pull_request_that_closes_a_triaged_issue_passes() {
        for name in ["bug", "enhancement", "documentation", "maintenance"] {
            let pull_request = PullRequest {
                labels: labels(&[name]),
                ..triaged_pull_request()
            };
            let issue = Issue {
                labels: labels(&["accepted", name]),
                ..triaged_issue(12)
            };

            assert_eq!(unready(&pull_request, &[issue]), [], "{name}");
        }
    }

    #[test]
    fn a_pull_request_needs_its_own_type_label_and_assignee() {
        let pull_request = PullRequest {
            labels: labels(&["accepted"]),
            assignees: Vec::new(),
            ..triaged_pull_request()
        };

        assert_eq!(
            unready(&pull_request, &[triaged_issue(12)]),
            [Missing::PullRequestType, Missing::PullRequestAssignee]
        );
    }

    #[test]
    fn a_pull_request_must_name_an_issue() {
        for body in [
            "",
            "Closes #",
            "see #12",
            "<!-- Closes #12 -->",
            "<!-- Closes #12",
        ] {
            let pull_request = PullRequest {
                body: body.to_owned(),
                ..triaged_pull_request()
            };

            assert_eq!(
                unready(&pull_request, &[triaged_issue(12)]),
                [Missing::Link],
                "{body}"
            );
        }
    }

    #[test]
    fn the_issue_must_be_open_here() {
        assert_eq!(
            unready(&triaged_pull_request(), &[triaged_issue(13)]),
            [Missing::OpenIssue(12)]
        );
    }

    #[test]
    fn an_untriaged_issue_names_each_gap() {
        let issue = Issue {
            labels: labels(&["needs-triage"]),
            assignees: Vec::new(),
            ..triaged_issue(12)
        };

        assert_eq!(
            unready(&triaged_pull_request(), &[issue]),
            [
                Missing::IssueAccepted(12),
                Missing::IssueType(12),
                Missing::IssueAssignee(12)
            ]
        );
    }

    #[test]
    fn every_open_issue_it_closes_must_be_triaged() {
        let pull_request = PullRequest {
            body: "Closes #12, fixes #13 and resolves #14".to_owned(),
            ..triaged_pull_request()
        };
        let unassigned = Issue {
            assignees: Vec::new(),
            ..triaged_issue(13)
        };

        assert_eq!(
            unready(&pull_request, &[triaged_issue(12), unassigned]),
            [Missing::IssueAssignee(13)]
        );
    }

    #[test]
    fn only_the_apps_of_this_repository_are_exempt() {
        let bare = |author| PullRequest {
            author,
            body: String::new(),
            labels: Vec::new(),
            assignees: Vec::new(),
        };

        for exempt in ["app/axelhamil-bot", "app/dependabot"] {
            assert_eq!(unready(&bare(author(exempt, true)), &[]), [], "{exempt}");
        }
        for (login, is_bot) in [
            ("axelhamil", false),
            ("dependabot", false),
            ("app/dependabot", false),
            ("app/some-agent", true),
        ] {
            assert_eq!(
                unready(&bare(author(login, is_bot)), &[]).len(),
                3,
                "{login}"
            );
        }
    }

    #[test]
    fn the_keywords_are_those_of_github() {
        let body = "close #1 Closes: #2\ncloses #2, closed #3 FIX #4 fixes #5 fixed #6 \
                    resolve #7 resolves #8 resolved #9 encloses #10 closes alice/nixos#11 closes #12a";

        assert_eq!(
            closed_issues(&author("alice", false), body).unwrap(),
            [1, 2, 3, 4, 5, 6, 7, 8, 9]
        );
    }

    #[test]
    fn the_changelog_a_bot_quotes_closes_nothing() {
        let quoted = "- fixes #12 (upstream changelog)";

        assert_eq!(
            closed_issues(&author("app/dependabot", true), quoted).unwrap(),
            [0; 0]
        );
    }
}
