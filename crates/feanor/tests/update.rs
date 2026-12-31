#![allow(clippy::disallowed_methods)]

use std::fs;
use std::process::Command;

use feanor_testkit::sandbox::write_executable;

#[test]
fn a_leading_double_dash_reaches_nh_with_the_arguments_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("seen");
    let nh = dir.path().join("nh");
    write_executable(
        &nh,
        &format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > {}\n", seen.display()),
    );

    let status = Command::new(env!("CARGO_BIN_EXE_feanor"))
        .args(["update", "--", "--show-trace"])
        .env("FEANOR_UPDATE_FLAKE", "github:alice/nixos")
        .env("PATH", dir.path())
        .status()
        .unwrap();

    assert!(status.success());
    assert_eq!(
        fs::read_to_string(&seen).unwrap(),
        "os\nswitch\n--\n--show-trace\n"
    );
}
