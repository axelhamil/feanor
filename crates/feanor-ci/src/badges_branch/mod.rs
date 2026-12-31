mod flaky_history;
mod infra;
mod publish;
mod read;

pub use flaky_history::{FlakyHistoryError, flaky_history};
pub use publish::{PublishError, Published, publish};
pub use read::{ReadError, read};

use std::time::Duration;

use feanor_kit::Git;

pub const BRANCH: &str = "badges";

pub const GIT_TIMEOUT: Duration = Duration::from_mins(45);

enum Fetched {
    Branch,
    NoBranch,
    Failed,
}

fn fetch_branch(git: &Git) -> Fetched {
    let head = format!("refs/heads/{BRANCH}");
    let listed = git
        .run(
            &git.invocation(&["ls-remote", "--exit-code", "origin", &head])
                .timeout(GIT_TIMEOUT)
                .discard_output(),
        )
        .unwrap_or_default();
    match listed.code {
        Some(0) => {}
        Some(2) => return Fetched::NoBranch,
        _ => return Fetched::Failed,
    }

    let fetched = git.run(
        &git.invocation(&["fetch", "-q", "--depth", "1", "origin", BRANCH])
            .timeout(GIT_TIMEOUT),
    );
    if fetched.is_ok_and(|fetched| fetched.succeeded()) {
        Fetched::Branch
    } else {
        Fetched::Failed
    }
}
