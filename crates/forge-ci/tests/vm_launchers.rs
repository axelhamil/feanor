#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::fs;
use std::process::{Command, Output};

fn check(files: &[(&str, &str)], run_scripts: &[&str]) -> Output {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    Command::new(env!("CARGO_BIN_EXE_forge-ci"))
        .arg("check-vm-launchers")
        .arg(dir.path())
        .args(run_scripts)
        .output()
        .unwrap()
}

#[test]
fn a_launcher_that_bypasses_machine_command_fails_with_its_line() {
    let output = check(
        &[
            (
                "features/disk/test.py",
                "machine = create_test_machine(oldmachine=machine, name=\"booted_machine\")\n",
            ),
            ("features/disk/notes.md", "create_test_machine()"),
        ],
        &[],
    );

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "A VM started without helpers.testMachineScript gets QEMU's default network card, which OVMF boots over PXE before the disk:
modules/features/disk/test.py:1: create_test_machine needs start_command=machine_command(...)
"
    );
}

#[test]
fn a_run_script_named_on_the_command_line_passes_silently() {
    let output = check(
        &[("flake/perf-test.py", "machine = create_machine(run)\n")],
        &["flake/perf-test.py"],
    );

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
}
