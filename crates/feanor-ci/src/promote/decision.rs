use crate::model::{HostChecks, JobStatus, Status};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Promote,
    Kept(String),
}

pub(super) fn decide(hosts: &HostChecks, statuses: &[JobStatus]) -> Vec<(String, Decision)> {
    hosts
        .iter()
        .map(|(host, checks)| (host.clone(), decision(checks, statuses)))
        .collect()
}

fn decision(checks: &[String], statuses: &[JobStatus]) -> Decision {
    let mut kept: Vec<String> = checks
        .iter()
        .flat_map(|check| {
            let mut found: Vec<&Status> = statuses
                .iter()
                .filter(|job| job.check == check)
                .map(|job| &job.status)
                .collect();
            if found.is_empty() {
                found.push(&Status::DidNotFinish);
            }
            found
                .into_iter()
                .filter(|status| **status != Status::Passed)
                .map(move |status| format!("{check} {status}"))
        })
        .collect();
    if kept.is_empty() {
        return Decision::Promote;
    }

    kept.sort();
    kept.dedup();
    Decision::Kept(kept.join(", "))
}
