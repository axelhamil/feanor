#![allow(clippy::unwrap_used)]

use feanor_kit::git::GitError;
use feanor_kit::{Answer, Git, Revision};
use feanor_testkit::FakeMachine;

const MERGE_BASE: &str = "git -C . merge-base --is-ancestor old new";

const RESOLVE: &str = "git -C . rev-parse --verify -q MERGE_HEAD";

fn revision(text: &str) -> Revision {
    text.parse().unwrap()
}

#[test]
fn a_name_resolves_to_its_commit_and_exit_1_means_it_names_none() {
    for (answer, expected) in [
        (Answer::ok("abc\n"), Some(revision("abc"))),
        (Answer::exited(1), None),
    ] {
        let machine = FakeMachine::new().answer(RESOLVE, answer);

        let found = Git::new(&machine, ".").resolve("MERGE_HEAD").unwrap();

        assert_eq!(found, expected);
    }
}

#[test]
fn a_repository_git_cannot_read_is_an_error_not_a_missing_name() {
    let machine = FakeMachine::new().answer(RESOLVE, Answer::exited(128));

    let error = Git::new(&machine, ".").resolve("MERGE_HEAD").unwrap_err();

    assert!(matches!(error, GitError::Refused { .. }));
}

#[test]
fn is_ancestor_runs_merge_base_and_maps_exit_1_to_false() {
    for (code, expected) in [(0, true), (1, false)] {
        let machine = FakeMachine::new().answer(MERGE_BASE, Answer::exited(code));

        let found = Git::new(&machine, ".")
            .is_ancestor(&revision("old"), &revision("new"))
            .unwrap();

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
        .is_ancestor(&revision("old"), &revision("new"))
        .unwrap_err();
    let missing = Git::new(&missing, ".")
        .is_ancestor(&revision("old"), &revision("new"))
        .unwrap_err();

    assert_eq!(
        unknown.to_string(),
        "cannot compare two commits: fatal: Not a valid commit name old"
    );
    assert!(matches!(missing, GitError::Run { .. }));
}
