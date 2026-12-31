#![allow(clippy::unwrap_used)]

use std::io;
use std::path::PathBuf;

use feanor_ci::badges_branch::{FlakyHistoryError, PublishError, ReadError};
use feanor_ci::jobs::JobsError;
use feanor_ci::model::CheckKey;
use feanor_ci::report::CausesError;
use feanor_ci::results::ResultsError;
use feanor_ci::{
    badges, boot_time, build, closure_diff, drv_unchanged, flaky, mirror, pin_kernels, plan,
    pr_policy, promote, report, reproducibility, try_install, vm_launchers,
};
use feanor_kit::{Coded, Exit, Pattern, ProviderFailure, RunError};

fn failure() -> io::Error {
    io::ErrorKind::Other.into()
}

fn invalid() -> serde_json::Error {
    serde_json::from_str::<u8>("").unwrap_err()
}

fn provider() -> ProviderFailure {
    ProviderFailure {
        action: "write",
        path: PathBuf::from("out"),
        source: failure(),
    }
}

fn unevaluated() -> JobsError {
    JobsError::DoesNotEvaluate(Vec::new())
}

fn shared() -> Vec<Box<dyn Coded>> {
    vec![
        Box::new(JobsError::Failed {
            command: "nix".to_owned(),
        }),
        Box::new(JobsError::Invalid {
            command: "nix".to_owned(),
            source: invalid(),
        }),
        Box::new(unevaluated()),
        Box::new(JobsError::Missing(CheckKey::new("x86_64-linux", "docs"))),
        Box::new(FlakyHistoryError::Fetch),
        Box::new(ReadError::NoFile("flaky.json".to_owned())),
        Box::new(ReadError::NoBranch),
        Box::new(ReadError::Fetch),
        Box::new(PublishError::NoDir(PathBuf::from("out"))),
        Box::new(PublishError::NoBadges(PathBuf::from("out"))),
        Box::new(PublishError::Fetch),
        Box::new(PublishError::Git("git add".to_owned())),
        Box::new(PublishError::Io {
            action: "copy the badges",
            source: failure(),
        }),
        Box::new(PublishError::Rejected),
        Box::new(CausesError::Fields { line: 1 }),
    ]
}

fn plan_build_report_promote_badges() -> Vec<Box<dyn Coded>> {
    vec![
        Box::new(plan::Error::Usage),
        Box::new(plan::Error::Jobs(unevaluated())),
        Box::new(plan::Error::Summary(provider())),
        Box::new(plan::Error::Print(failure())),
        Box::new(build::Error::Usage),
        Box::new(build::Error::Files(provider())),
        Box::new(report::Error::Usage),
        Box::new(report::Error::Causes(CausesError::Fields { line: 1 })),
        Box::new(report::Error::Print(failure())),
        Box::new(promote::Error::Usage),
        Box::new(promote::Error::Environment("PLANNED")),
        Box::new(promote::Error::SigningKey(failure())),
        Box::new(badges::Error::Usage),
        Box::new(badges::Error::NoSummary(PathBuf::from("summary.md"))),
        Box::new(badges::Error::Serialize(invalid())),
        Box::new(badges::Error::Files(provider())),
        Box::new(badges::Error::Publish(PublishError::Rejected)),
        Box::new(badges::Error::Read(ReadError::NoBranch)),
        Box::new(badges::Error::Read(ReadError::Fetch)),
    ]
}

fn derivations_reproducibility_flaky() -> Vec<Box<dyn Coded>> {
    vec![
        Box::new(drv_unchanged::Error::Usage),
        Box::new(drv_unchanged::Error::Base("develop".to_owned())),
        Box::new(drv_unchanged::Error::Failed("nix".to_owned())),
        Box::new(drv_unchanged::Error::Hosts(unevaluated())),
        Box::new(reproducibility::Error::Usage),
        Box::new(reproducibility::Error::Hosts("nix".to_owned())),
        Box::new(reproducibility::Error::HostsInvalid("nix".to_owned())),
        Box::new(reproducibility::Error::Io {
            action: "run nix build",
            source: failure(),
        }),
        Box::new(flaky::run::Error::Usage),
        Box::new(flaky::run::Error::Io {
            action: "write the result",
            source: failure(),
        }),
        Box::new(flaky::run::Error::Stream(failure())),
        Box::new(flaky::plan::Error::Usage),
        Box::new(flaky::plan::Error::History(FlakyHistoryError::Fetch)),
        Box::new(flaky::plan::Error::Git(RunError::TimedOut)),
        Box::new(flaky::plan::Error::NoTree("fatal".to_owned())),
        Box::new(flaky::plan::Error::Jobs(unevaluated())),
        Box::new(flaky::plan::Error::DoesNotEvaluate(unevaluated())),
        Box::new(flaky::plan::Error::Print(failure())),
        Box::new(flaky::report::Error::Usage),
        Box::new(flaky::report::Error::Variable {
            variable: "MATRIX",
            source: invalid(),
        }),
        Box::new(flaky::report::Error::Result {
            path: PathBuf::from("result.json"),
            source: ResultsError::Read(failure()),
        }),
        Box::new(flaky::report::Error::History(FlakyHistoryError::Fetch)),
        Box::new(flaky::report::Error::Write(provider())),
    ]
}

fn boot_time_closure_diff_mirror_pin_kernels() -> Vec<Box<dyn Coded>> {
    vec![
        Box::new(boot_time::Error::Evaluation {
            installable: ".#ci.hosts".to_owned(),
            exit: Exit::Child(7),
        }),
        Box::new(boot_time::Error::Evaluated {
            installable: ".#ci.hosts".to_owned(),
            source: invalid(),
        }),
        Box::new(boot_time::Error::Record {
            host: "example".to_owned(),
            source: invalid(),
        }),
        Box::new(boot_time::Error::Files(provider())),
        Box::new(closure_diff::Error::Hosts(invalid())),
        Box::new(closure_diff::Error::Nvd(RunError::TimedOut)),
        Box::new(closure_diff::Error::Print(failure())),
        Box::new(mirror::Error::Push(RunError::TimedOut)),
        Box::new(pin_kernels::Error::NoToken("feanor".to_owned())),
        Box::new(pin_kernels::Error::Pins(invalid())),
    ]
}

fn pr_policy() -> Vec<Box<dyn Coded>> {
    vec![
        Box::new(pr_policy::Error::Run {
            command: "gh pr view".to_owned(),
            source: RunError::TimedOut,
        }),
        Box::new(pr_policy::Error::GitHub {
            command: "gh pr view".to_owned(),
            reason: "HTTP 502".to_owned(),
        }),
        Box::new(pr_policy::Error::Answer {
            command: "gh pr view".to_owned(),
            source: invalid(),
        }),
    ]
}

fn try_install_vm_launchers() -> Vec<Box<dyn Coded>> {
    vec![
        Box::new(try_install::Error::Device("/dev/sda".to_owned())),
        Box::new(try_install::Error::Host {
            host: "nowhere".to_owned(),
            known: "example".to_owned(),
        }),
        Box::new(try_install::Error::Kvm(PathBuf::from("/dev/kvm"))),
        Box::new(try_install::Error::NoHome),
        Box::new(try_install::Error::NoIso(PathBuf::from("iso"))),
        Box::new(try_install::Error::NoSocket),
        Box::new(try_install::Error::Files(provider())),
        Box::new(try_install::Error::Run(RunError::TimedOut)),
        Box::new(vm_launchers::Error::Read(provider())),
        Box::new(vm_launchers::Error::Pattern(
            Pattern::new("(").is_match("").unwrap_err(),
        )),
    ]
}

#[test]
fn error_codes() {
    let errors = shared()
        .into_iter()
        .chain(plan_build_report_promote_badges())
        .chain(derivations_reproducibility_flaky())
        .chain(boot_time_closure_diff_mirror_pin_kernels())
        .chain(pr_policy())
        .chain(try_install_vm_launchers());

    let table: Vec<String> = errors
        .map(|error| format!("{} -> {}", error.code(), error.exit().code()))
        .collect();

    insta::assert_snapshot!("error_codes", table.join("\n"));
}
