#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::disallowed_methods
)]

use std::fs;
use std::io;

use forge_kit::os::mount::TempMounts;
use forge_kit::{Answer, Mounts};
use forge_testkit::{Expect, FakeMachine};

fn mounter(mount_fails: bool) -> FakeMachine {
    let machine = FakeMachine::new().otherwise(Answer::ok(""));
    if !mount_fails {
        return machine;
    }
    machine.answer(
        Expect::starts_with("mount "),
        Answer::failed("mount: wrong fs type\n"),
    )
}

#[test]
fn the_read_only_mount_is_released_when_the_copy_fails() {
    let root = tempfile::tempdir().unwrap();
    let commands = mounter(false);
    let mounts = TempMounts::under(&commands, root.path().to_path_buf());

    let copied: io::Result<()> = (|| {
        let mount = mounts.mount_read_only("/dev/vdb1", "ro,nodev")?;
        assert!(mount.path().is_dir());
        Err(io::Error::other("disk full"))
    })();

    assert!(copied.is_err());
    let ran = commands.ran.borrow();
    assert_eq!(ran.len(), 2);
    assert!(ran[0].starts_with("mount -o ro,nodev /dev/vdb1 "));
    assert!(ran[1].starts_with("umount "));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn a_mount_that_cannot_run_says_why_and_removes_its_directory() {
    let root = tempfile::tempdir().unwrap();
    let commands = FakeMachine::new().missing(Expect::starts_with("mount "), "mount");
    let mounts = TempMounts::under(&commands, root.path().to_path_buf());

    let error = mounts.mount_read_only("/dev/vdb1", "ro").err().unwrap();

    assert_eq!(
        error.to_string(),
        "cannot mount /dev/vdb1: cannot run mount: No such file or directory (os error 2)"
    );
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn a_failed_mount_removes_its_directory_and_unmounts_nothing() {
    let root = tempfile::tempdir().unwrap();
    let commands = mounter(true);
    let mounts = TempMounts::under(&commands, root.path().to_path_buf());

    let error = mounts.mount_read_only("/dev/vdb1", "ro").err().unwrap();

    assert_eq!(
        error.to_string(),
        "cannot mount /dev/vdb1: mount: wrong fs type"
    );
    assert_eq!(commands.ran.borrow().len(), 1);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn two_mounts_get_two_directories() {
    let root = tempfile::tempdir().unwrap();
    let commands = mounter(false);
    let mounts = TempMounts::under(&commands, root.path().to_path_buf());

    let first = mounts.mount_read_only("/dev/vdb1", "ro").unwrap();
    let second = mounts.mount_read_only("/dev/vdc1", "ro").unwrap();

    assert_ne!(first.path(), second.path());
}
