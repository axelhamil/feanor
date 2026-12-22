#![allow(clippy::unwrap_used)]

use forge_kit::git::GitError;
use forge_kit::{Answer, Git};
use forge_testkit::FakeMachine;

const MERGE_BASE: &str = "git -C . merge-base --is-ancestor old new";

#[test]
fn is_ancestor_runs_merge_base_and_maps_exit_1_to_false() {
    for (code, expected) in [(0, true), (1, false)] {
        let machine = FakeMachine::new().answer(MERGE_BASE, Answer::exited(code));

        let found = Git::new(&machine, ".").is_ancestor("old", "new").unwrap();

        assert_eq!(found, expected, "exit {code}");
        assert_eq!(machine.ran(), [MERGE_BASE]);
    }
}

#[test]
fn an_unknown_commit_or_a_missing_git_is_an_error_not_an_unrelated_commit() {
    let unknown = FakeMachine::new().answer(
        MERGE_BASE,
        Answer {
            stderr: "fatal: Not a valid commit name old\n".to_owned(),
            ..Answer::exited(128)
        },
    );
    let missing = FakeMachine::new().missing(MERGE_BASE, "git");

    let unknown = Git::new(&unknown, ".")
        .is_ancestor("old", "new")
        .unwrap_err();
    let missing = Git::new(&missing, ".")
        .is_ancestor("old", "new")
        .unwrap_err();

    assert_eq!(
        unknown.to_string(),
        "cannot compare two commits: fatal: Not a valid commit name old"
    );
    assert!(matches!(missing, GitError::Run { .. }));
}
