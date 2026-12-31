use std::time::Duration;

use feanor_kit::{Git, Revision};

use crate::app::signature::Signers;
use crate::domain::sources::Found;
use crate::error::Error;

const SOURCE_TIMEOUT: Duration = Duration::from_secs(60);
const NO_MATCHING_REF: i32 = 2;

enum Listing {
    Served,
    NoBranch,
    NoAnswer,
}

pub(crate) fn find(
    git: &Git,
    sources: &[String],
    branch: &str,
    signers: Option<&Signers>,
) -> Result<Found, Error> {
    let head = format!("refs/heads/{branch}");
    let mut answered = false;
    let mut refusals = Vec::new();

    for (index, candidate) in sources.iter().enumerate() {
        match listing(git, candidate, &head) {
            Listing::Served => {}
            Listing::NoBranch => {
                answered = true;
                continue;
            }
            Listing::NoAnswer => continue,
        }

        let reference = format!("refs/candidates/{index}");
        if !fetched(git, candidate, &head, &reference) {
            continue;
        }
        let commit = commit_of(git, reference)?;

        if let Some(reason) = signers.and_then(|signers| signers.refusal(&commit)) {
            refusals.push(format!("{candidate}: {reason}"));
            continue;
        }
        return Ok(Found::Source {
            source: candidate.clone(),
            to: commit,
        });
    }

    if !refusals.is_empty() {
        return Ok(Found::Refused(refusals));
    }
    if answered {
        return Ok(Found::Waiting);
    }
    Ok(Found::Unreachable)
}

fn listing(git: &Git, candidate: &str, head: &str) -> Listing {
    let listed = git
        .remote(
            &[
                "ls-remote",
                "--quiet",
                "--exit-code",
                "--end-of-options",
                candidate,
                head,
            ],
            SOURCE_TIMEOUT,
        )
        .unwrap_or_default();
    match listed.code {
        Some(0) => Listing::Served,
        Some(NO_MATCHING_REF) => Listing::NoBranch,
        _ => Listing::NoAnswer,
    }
}

fn fetched(git: &Git, candidate: &str, head: &str, reference: &str) -> bool {
    let refspec = format!("+{head}:{reference}");
    git.fetch(
        &[
            "--quiet",
            "--no-tags",
            "--end-of-options",
            candidate,
            &refspec,
        ],
        SOURCE_TIMEOUT,
    )
    .is_ok_and(|fetched| fetched.succeeded())
}

fn commit_of(git: &Git, reference: String) -> Result<Revision, Error> {
    let parsed = match git.loud(&["rev-parse", &reference]) {
        Ok(parsed) => parsed,
        Err(error) => {
            return Err(Error::ReadCandidate {
                reference,
                source: Some(error),
            });
        }
    };
    parsed
        .line()
        .parse()
        .ok()
        .filter(|_| parsed.succeeded())
        .ok_or(Error::ReadCandidate {
            reference,
            source: None,
        })
}

#[cfg(test)]
mod tests {
    use std::ops::Deref;
    use std::path::Path;

    use feanor_kit::Answer;
    use feanor_testkit::FakeMachine;

    use super::*;

    fn revision(text: &str) -> Revision {
        text.parse().unwrap()
    }

    struct Remote(FakeMachine);

    impl Default for Remote {
        fn default() -> Self {
            Self(FakeMachine::new().otherwise(Answer::exited(128)))
        }
    }

    impl Deref for Remote {
        type Target = FakeMachine;

        fn deref(&self) -> &FakeMachine {
            &self.0
        }
    }

    impl Remote {
        fn answer(self, command_line: &str, answer: Answer) -> Self {
            Self(self.0.answer(command_line, answer))
        }

        fn listed(self, url: &str, code: i32) -> Self {
            self.answer(
                &format!(
                    "git ls-remote --quiet --exit-code --end-of-options {url} refs/heads/deploy/machine"
                ),
                Answer::exited(code),
            )
        }

        fn fetched(self, url: &str, index: usize, commit: &str) -> Self {
            self.answer(
                &format!("git -C /repo fetch --quiet --no-tags --end-of-options {url} +refs/heads/deploy/machine:refs/candidates/{index}"),
                Answer::ok(""),
            )
            .answer(
                &format!("git -C /repo rev-parse refs/candidates/{index}"),
                Answer::ok(&format!("{commit}\n")),
            )
        }

        fn signed(self, commit: &str, verified: bool, subject: &str) -> Self {
            let signers = "git -C /repo -c gpg.format=ssh -c gpg.ssh.allowedSignersFile=/signers -c gpg.openpgp.program=false -c gpg.x509.program=false";
            self.answer(
                &format!("{signers} verify-commit {commit}"),
                Answer::exited(i32::from(!verified)),
            )
            .answer(
                &format!("git -C /repo log -1 --format=%s {commit}"),
                Answer::ok(&format!("{subject}\n")),
            )
            .answer(
                &format!("{signers} log -1 --format=%G? {commit}"),
                Answer::ok("N\n"),
            )
            .answer(
                &format!("git -C /repo cat-file commit {commit}"),
                Answer::ok("tree t\n\nsubject\n"),
            )
        }

        fn find(&self, sources: &[&str], signed: bool) -> Found {
            let git = Git::new(&self.0, "/repo");
            let signers = Signers::new(&git, "machine", Path::new("/signers"));
            let sources: Vec<String> = sources.iter().map(|&url| url.to_owned()).collect();
            find(&git, &sources, "deploy/machine", signed.then_some(&signers)).unwrap()
        }
    }

    #[test]
    fn a_source_without_the_branch_means_ci_has_not_promoted_yet() {
        let remote = Remote::default().listed("https://a", 2);

        assert_eq!(remote.find(&["https://a"], false), Found::Waiting);
    }

    #[test]
    fn no_source_answering_is_unreachable() {
        let remote = Remote::default().listed("https://a", 128);

        assert_eq!(
            remote.find(&["https://a", "https://b"], false),
            Found::Unreachable
        );
    }

    #[test]
    fn a_failed_fetch_falls_through_to_the_next_source() {
        let remote = Remote::default()
            .listed("https://a", 0)
            .listed("https://b", 0)
            .fetched("https://b", 1, "beef");

        assert_eq!(
            remote.find(&["https://a", "https://b"], false),
            Found::Source {
                source: "https://b".to_owned(),
                to: revision("beef")
            }
        );
    }

    #[test]
    fn the_first_source_serving_the_branch_wins() {
        let remote = Remote::default()
            .listed("https://a", 0)
            .fetched("https://a", 0, "cafe");

        assert_eq!(
            remote.find(&["https://a", "https://b"], false),
            Found::Source {
                source: "https://a".to_owned(),
                to: revision("cafe")
            }
        );
        assert!(
            remote
                .ran
                .borrow()
                .iter()
                .all(|line| !line.contains("https://b"))
        );
    }

    #[test]
    fn a_signature_refusal_is_collected_and_the_next_source_tried() {
        let remote = Remote::default()
            .listed("https://a", 0)
            .fetched("https://a", 0, "bad")
            .signed("bad", false, "deploy machine: checks passed for x")
            .listed("https://b", 0)
            .fetched("https://b", 1, "good")
            .signed("good", true, "deploy machine: checks passed for x");

        assert_eq!(
            remote.find(&["https://a", "https://b"], true),
            Found::Source {
                source: "https://b".to_owned(),
                to: revision("good")
            }
        );
    }

    #[test]
    fn refusals_win_over_a_source_without_the_branch() {
        let remote = Remote::default()
            .listed("https://a", 2)
            .listed("https://b", 0)
            .fetched("https://b", 1, "other")
            .signed("other", true, "deploy laptop: checks passed for x");

        assert_eq!(
            remote.find(&["https://a", "https://b"], true),
            Found::Refused(vec!["https://b: signed for another host".to_owned()])
        );
    }

    #[test]
    fn each_signature_failure_has_its_reason() {
        let signers = "git -C /repo -c gpg.format=ssh -c gpg.ssh.allowedSignersFile=/signers -c gpg.openpgp.program=false -c gpg.x509.program=false";
        let cases = [
            ("N", "tree t\n\nsubject\n", "unsigned"),
            (
                "N",
                "tree t\ngpgsig -----BEGIN PGP SIGNATURE-----\n\nsubject\n",
                "not signed with an SSH key",
            ),
            ("B", "", "signature invalid"),
            ("E", "", "signed by a key not in update.signers"),
        ];

        for (status, raw, reason) in cases {
            let remote = Remote::default()
                .answer(
                    &format!("{signers} log -1 --format=%G? c"),
                    Answer::ok(&format!("{status}\n")),
                )
                .answer("git -C /repo cat-file commit c", Answer::ok(raw));
            let git = Git::new(&remote.0, "/repo");
            let signers = Signers::new(&git, "machine", Path::new("/signers"));

            assert_eq!(signers.refusal(&revision("c")), Some(reason), "{status}");
        }
    }
}
