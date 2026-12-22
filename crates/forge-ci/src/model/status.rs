use std::fmt;

use serde::{Deserialize, Serialize};

use super::check_key::CheckKey;
use super::plan::{PlannedJob, SkipReason, SkippedJob};
use super::result::{CheckResult, by_key};

const PASSED: &str = "passed";
const FAILED: &str = "failed";
const DID_NOT_FINISH: &str = "did not finish";
const SKIPPED: &str = "skipped";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Status {
    Passed,
    Failed,
    DidNotFinish,
    Skipped,
    Other(String),
}

impl Status {
    #[must_use]
    pub fn from_outcome(outcome: &str) -> Self {
        match outcome {
            PASSED => Self::Passed,
            FAILED => Self::Failed,
            DID_NOT_FINISH => Self::DidNotFinish,
            SKIPPED => Self::Skipped,
            other => Self::Other(other.to_owned()),
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Passed => PASSED,
            Self::Failed => FAILED,
            Self::DidNotFinish => DID_NOT_FINISH,
            Self::Skipped => SKIPPED,
            Self::Other(outcome) => outcome,
        }
    }
}

impl From<String> for Status {
    fn from(outcome: String) -> Self {
        Self::from_outcome(&outcome)
    }
}

impl From<Status> for String {
    fn from(status: Status) -> Self {
        status.as_str().to_owned()
    }
}

impl fmt::Display for Status {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobStatus<'a> {
    pub check: &'a str,
    pub system: &'a str,
    pub vm: bool,
    pub status: Status,
}

#[must_use]
pub fn statuses<'a>(
    planned: &'a [PlannedJob],
    skipped: &'a [SkippedJob],
    results: &[CheckResult],
) -> Vec<JobStatus<'a>> {
    let outcomes = by_key(results);
    let planned = planned.iter().map(|job| {
        let outcome = outcomes
            .get(&CheckKey::new(&job.system, &job.check))
            .and_then(|result| result.outcome.clone());
        JobStatus {
            check: &job.check,
            system: &job.system,
            vm: job.vm,
            status: outcome.unwrap_or(Status::DidNotFinish),
        }
    });
    let skipped = skipped.iter().map(|job| JobStatus {
        check: &job.check,
        system: &job.system,
        vm: job.vm,
        status: if job.reason == SkipReason::Cached {
            Status::Passed
        } else {
            Status::Skipped
        },
    });
    planned.chain(skipped).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planned(check: &str, system: &str, vm: bool) -> PlannedJob {
        PlannedJob {
            check: check.to_owned(),
            system: system.to_owned(),
            vm,
            ..PlannedJob::default()
        }
    }

    fn skipped(check: &str, reason: SkipReason) -> SkippedJob {
        SkippedJob {
            check: check.to_owned(),
            system: "x86_64-linux".to_owned(),
            vm: true,
            reason,
        }
    }

    fn result(check: &str, system: &str, outcome: Option<&str>) -> CheckResult {
        CheckResult {
            check: check.to_owned(),
            system: system.to_owned(),
            outcome: outcome.map(Status::from_outcome),
            ..CheckResult::default()
        }
    }

    #[test]
    fn a_planned_check_takes_its_outcome_or_did_not_finish() {
        let planned = [
            planned("example-toplevel", "x86_64-linux", false),
            planned("example-boots", "x86_64-linux", true),
            planned("example-boots", "aarch64-linux", true),
            planned("docs", "x86_64-linux", false),
            planned("feature-ssh", "x86_64-linux", true),
        ];
        let results = [
            result("example-toplevel", "x86_64-linux", Some("passed")),
            result("example-boots", "x86_64-linux", Some("failed")),
            result("docs", "x86_64-linux", Some("timed out")),
            result("feature-ssh", "x86_64-linux", None),
        ];
        let statuses: Vec<Status> = statuses(&planned, &[], &results)
            .into_iter()
            .map(|job| job.status)
            .collect();
        assert_eq!(
            statuses,
            [
                Status::Passed,
                Status::Failed,
                Status::DidNotFinish,
                Status::Other("timed out".to_owned()),
                Status::DidNotFinish,
            ]
        );
    }

    #[test]
    fn a_skipped_check_passed_when_cached_and_is_skipped_otherwise() {
        let skipped = [
            skipped("feature-ssh", SkipReason::Cached),
            skipped("example-pi-sd-image", SkipReason::CompilesAKernel),
        ];
        let results = [result("feature-ssh", "x86_64-linux", Some("failed"))];
        let statuses = statuses(&[], &skipped, &results);
        assert_eq!(statuses[0].status, Status::Passed);
        assert_eq!(statuses[1].status, Status::Skipped);
        assert!(statuses[0].vm);
        assert_eq!(statuses[1].check, "example-pi-sd-image");
    }

    #[test]
    fn the_last_result_of_a_check_wins() {
        let results = [
            result("docs", "x86_64-linux", Some("failed")),
            result("docs", "x86_64-linux", Some("passed")),
        ];
        let planned = [planned("docs", "x86_64-linux", false)];
        let statuses = statuses(&planned, &[], &results);
        assert_eq!(statuses[0].status, Status::Passed);
    }

    #[test]
    fn a_status_reads_as_the_shell_wrote_it() {
        let texts: Vec<String> = [
            Status::Passed,
            Status::Failed,
            Status::DidNotFinish,
            Status::Skipped,
            Status::Other("timed out".to_owned()),
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        assert_eq!(
            texts,
            ["passed", "failed", "did not finish", "skipped", "timed out"]
        );
        assert_eq!(Status::from_outcome("failed"), Status::Failed);
    }
}
