#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::fs;
use std::process::{Command, Output};

fn check(files: &[(&str, &str)], run_scripts: &[&str]) -> Output {
    let dir = tempfile::tempdir().unwrap();
    for scanned in ["hosts", "lib", "modules", "tooling"] {
        fs::create_dir(dir.path().join(scanned)).unwrap();
    }
    for (name, text) in files {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    Command::new(env!("CARGO_BIN_EXE_feanor-ci"))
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
                "modules/features/disk/test.py",
                "machine = create_test_machine(oldmachine=machine, name=\"booted_machine\")\n",
            ),
            ("modules/features/disk/notes.md", "create_test_machine()"),
        ],
        &[],
    );

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "A VM started without testMachineScript (lib/testing) gets QEMU's default network card, which OVMF boots over PXE before the disk:
modules/features/disk/test.py:1: create_test_machine needs start_command=machine_command(...)
"
    );
}

#[test]
fn a_run_script_named_on_the_command_line_passes_silently() {
    let output = check(
        &[(
            "tooling/host-checks/perf-test.py",
            "machine = create_machine(run)\n",
        )],
        &["tooling/host-checks/perf-test.py"],
    );

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
}

#[test]
fn the_test_of_a_host_and_the_tooling_are_checked_too() {
    let output = check(
        &[
            ("hosts/box/test.py", "machine = create_machine(disk)\n"),
            (
                "tooling/installer/test.py",
                "machine = create_machine(disk)\n",
            ),
        ],
        &[],
    );

    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr.lines().skip(1).collect::<Vec<_>>(),
        [
            "hosts/box/test.py:1: create_machine needs start_command=machine_command(...)",
            "tooling/installer/test.py:1: create_machine needs start_command=machine_command(...)",
        ]
    );
}

#[test]
fn a_launcher_of_lib_is_allowed_in_the_tests_of_the_modules_and_lib_is_checked_too() {
    let output = check(
        &[
            (
                "lib/testing/machine.py",
                "def create_uefi_machine(disk):\n    return create_machine(disk)\n",
            ),
            ("modules/test.py", "machine = create_uefi_machine(disk)\n"),
        ],
        &[],
    );

    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr.lines().skip(1).collect::<Vec<_>>(),
        ["lib/testing/machine.py:2: create_machine needs start_command=machine_command(...)"]
    );
}
