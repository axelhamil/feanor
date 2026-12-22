#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::fs;

use forge_testkit::FakeBin;
use forge_testkit::sandbox::sandboxed;

const SEARCH_FAILED: &str = "keyctl_search: Required key not available\n";

#[test]
fn a_boot_without_a_linked_volume_key_ends_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let config = root.join("enroll.json");
    fs::write(
        &config,
        r#"{ "luksDevice": "/dev/fake", "volumeKeyDescription": "cryptsetup:vk", "pcrs": "7" }"#,
    )
    .unwrap();
    FakeBin::under(root)
        .bash("cryptsetup", r#"echo '{"keyslots":{"0":{}},"tokens":{}}'"#)
        .bash(
            "keyctl",
            "echo 'keyctl_search: Required key not available' >&2\nexit 1",
        );

    let output = sandboxed(
        env!("CARGO_BIN_EXE_forge").as_ref(),
        root,
        &root.join("bin"),
        root,
    )
    .args(["enroll", "tpm2"])
    .env("FORGE_ENROLL_CONFIG", &config)
    .env("RUNTIME_DIRECTORY", root)
    .output()
    .unwrap();

    assert_eq!(String::from_utf8_lossy(&output.stderr), SEARCH_FAILED);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "No volume key of /dev/fake linked at this boot, nothing to enroll\n"
    );
    assert!(output.status.success());
}
