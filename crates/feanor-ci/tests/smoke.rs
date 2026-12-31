#![allow(clippy::disallowed_methods)]

use std::path::Path;

use feanor_testkit::sandbox::sandboxed;

#[test]
fn help_lists_every_subcommand() {
    let dir = tempfile::tempdir().unwrap();
    let output = sandboxed(
        Path::new(env!("CARGO_BIN_EXE_feanor-ci")),
        dir.path(),
        dir.path(),
        dir.path(),
    )
    .arg("--help")
    .output()
    .unwrap();

    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for subcommand in [
        "plan",
        "build",
        "report",
        "promote",
        "badges",
        "reproducibility",
        "flaky",
        "flaky-plan",
        "flaky-report",
    ] {
        assert!(
            help.contains(&format!("  {subcommand} ")),
            "{subcommand} is missing from {help}"
        );
    }
}
