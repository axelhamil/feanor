#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::fs;
use std::path::Path;
use std::process::Output;

use feanor_testkit::FakeBin;
use feanor_testkit::sandbox::sandboxed;

const SEARCH_FAILED: &str = "keyctl_search: Required key not available\n";
const NOTHING_LINKED: &str = "No volume key of /dev/fake linked at this boot, nothing to enroll\n";

fn enroll(root: &Path, method: &str) -> Output {
    let config = root.join("enroll.json");
    fs::write(
        &config,
        r#"{ "luksDevice": "/dev/fake", "volumeKeyDescription": "cryptsetup:vk", "pcrs": "7" }"#,
    )
    .unwrap();
    sandboxed(
        env!("CARGO_BIN_EXE_feanor").as_ref(),
        root,
        &root.join("bin"),
        root,
    )
    .args(["enroll", method])
    .env("FEANOR_ENROLL_CONFIG", &config)
    .env("RUNTIME_DIRECTORY", root)
    .output()
    .unwrap()
}

fn enroll_tpm2(keyctl: &str) -> Output {
    let dir = tempfile::tempdir().unwrap();
    FakeBin::under(dir.path())
        .bash("cryptsetup", r#"echo '{"keyslots":{"0":{}},"tokens":{}}'"#)
        .bash("keyctl", keyctl);
    enroll(dir.path(), "tpm2")
}

#[test]
fn a_boot_without_a_linked_volume_key_ends_at_once() {
    let output = enroll_tpm2("echo 'keyctl_search: Required key not available' >&2\nexit 1");

    assert_eq!(String::from_utf8_lossy(&output.stderr), SEARCH_FAILED);
    assert_eq!(String::from_utf8_lossy(&output.stdout), NOTHING_LINKED);
    assert!(output.status.success());
}

#[test]
fn a_child_killed_while_feanor_is_asked_to_stop_is_not_reported() {
    let killed = enroll_tpm2("kill -KILL $$");
    let stopped = enroll_tpm2("kill -TERM $PPID\nkill -KILL $$");

    assert_eq!(
        String::from_utf8_lossy(&killed.stderr),
        "keyctl was killed by signal 9\n"
    );
    assert_eq!(String::from_utf8_lossy(&stopped.stderr), "");
}

#[test]
fn a_killed_attached_command_exits_128_plus_the_signal_and_is_named() {
    let dir = tempfile::tempdir().unwrap();
    FakeBin::under(dir.path()).bash("systemd-cryptenroll", "kill -KILL $$");

    let output = enroll(dir.path(), "fido2");

    assert_eq!(output.status.code(), Some(137));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "systemd-cryptenroll was killed by signal 9\n"
    );
}

#[test]
fn an_attached_command_that_cannot_start_says_why() {
    let dir = tempfile::tempdir().unwrap();
    FakeBin::under(dir.path());

    let output = enroll(dir.path(), "fido2");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "feanor enroll fido2: cannot run systemd-cryptenroll: No such file or directory (os error 2)\n"
    );
}
