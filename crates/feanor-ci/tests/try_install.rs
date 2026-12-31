#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use feanor_testkit::FakeBin;
use feanor_testkit::sandbox::sandboxed;
use rustix::process::{Pid, Signal, kill_process, test_kill_process};

const FAKE_NIX: &str = r#"
echo "nix $*" >>"$CALLS"
echo "$ISO_OUT"
"#;

const FAKE_QEMU_IMG: &str = r#"
echo "qemu-img $*" >>"$CALLS"
echo "blank $6" >"$5"
"#;

const FAKE_SWTPM: &str = r#"
printf 'swtpm\n' >>"$CALLS"
printf '  %s\n' "$@" >>"$CALLS"
socket=${5#type=unixio,path=}
pid_file=${7#file=}
sleep 300 </dev/null >/dev/null 2>&1 &
echo $! >"$pid_file"
echo $! >"$SWTPM_PID"
[ -n "${NO_SOCKET:-}" ] || ln -s "$SOCKET" "$socket"
exit "${SWTPM_EXIT:-0}"
"#;

const FAKE_QEMU: &str = r#"
printf 'qemu\n' >>"$CALLS"
printf '  %s\n' "$@" >>"$CALLS"
echo $$ >"$QEMU_PID.new"
mv "$QEMU_PID.new" "$QEMU_PID"
[ -z "${QEMU_HANGS:-}" ] || exec sleep 300
[ -z "${QEMU_KILLED:-}" ] || kill -KILL $$
exit "${QEMU_EXIT:-0}"
"#;

struct Sandbox {
    dir: tempfile::TempDir,
    _socket: UnixListener,
}

impl Sandbox {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        FakeBin::under(dir.path())
            .bash("nix", FAKE_NIX)
            .bash("qemu-img", FAKE_QEMU_IMG)
            .bash("swtpm", FAKE_SWTPM)
            .bash("qemu-system-x86_64", FAKE_QEMU)
            .real("sleep")
            .real("ln")
            .real("mv");
        fs::create_dir_all(at("out/iso")).unwrap();
        fs::create_dir(at("run")).unwrap();
        fs::write(at("out/iso/installer.iso"), "").unwrap();
        fs::write(at("kvm"), "").unwrap();
        fs::write(at("OVMF_VARS.fd"), "blank variables").unwrap();
        fs::set_permissions(at("OVMF_VARS.fd"), fs::Permissions::from_mode(0o444)).unwrap();
        Self {
            _socket: UnixListener::bind(at("socket")).unwrap(),
            dir,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn state(&self) -> PathBuf {
        self.path("state/try-install/example")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = sandboxed(
            Path::new(env!("CARGO_BIN_EXE_feanor-ci")),
            self.dir.path(),
            &self.path("bin"),
            &self.path("home"),
        );
        command
            .env("INSTALLER_HOSTS", "example example-laptop")
            .env("KVM_DEVICE", self.path("kvm"))
            .env("FIRMWARE", "/ovmf/OVMF_CODE.fd")
            .env("FIRMWARE_VARS", self.path("OVMF_VARS.fd"))
            .env("XDG_STATE_HOME", self.path("state"))
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("CALLS", self.path("calls"))
            .env("ISO_OUT", self.path("out"))
            .env("SOCKET", self.path("socket"))
            .env("SWTPM_PID", self.path("swtpm.pid"))
            .env("QEMU_PID", self.path("qemu.pid"))
            .arg("try-install")
            .args(args);
        command
    }

    fn run(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        self.command(args)
            .envs(envs.iter().copied())
            .output()
            .unwrap()
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.path("calls")).unwrap_or_default()
    }

    fn pid(&self, name: &str) -> Pid {
        let file = self.path(name);
        let pid = within(Duration::from_secs(10), || {
            fs::read_to_string(&file).ok()?.trim().parse().ok()
        });
        Pid::from_raw(pid.unwrap()).unwrap()
    }

    fn assert_cleaned(&self) {
        assert!(is_gone(self.pid("swtpm.pid")), "swtpm still runs");
        assert_eq!(fs::read_dir(self.path("run")).unwrap().count(), 0);
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        for name in ["swtpm.pid", "qemu.pid"] {
            let pid = fs::read_to_string(self.path(name))
                .ok()
                .and_then(|pid| pid.trim().parse().ok())
                .and_then(Pid::from_raw);
            if let Some(pid) = pid {
                let _ = kill_process(pid, Signal::KILL);
            }
        }
    }
}

fn within<T>(limit: Duration, mut read: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if let Some(value) = read() {
            return Some(value);
        }
        thread::sleep(Duration::from_millis(20));
    }
    None
}

fn is_gone(pid: Pid) -> bool {
    within(Duration::from_secs(10), || test_kill_process(pid).err()).is_some()
}

fn exit_status(child: &mut Child) -> ExitStatus {
    let status = within(Duration::from_secs(15), || child.try_wait().unwrap());
    if status.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    status.unwrap()
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn every_refusal_creates_nothing_and_builds_nothing() {
    for (args, code, says) in [
        (&["example", "/dev/sda"][..], 1, "never touches a real disk"),
        (&["/dev/nvme0n1"], 1, "never touches a real disk"),
        (
            &["example", "--disk-size", "/dev/sdb"],
            1,
            "never touches a real disk",
        ),
        (
            &["example", "--disk-size=/dev/sdb"],
            1,
            "never touches a real disk",
        ),
        (&["--help", "/dev/sda"], 1, "never touches a real disk"),
        (&["/dev/sda", "--nope"], 1, "never touches a real disk"),
        (
            &["nowhere"],
            1,
            "no installer for nowhere, hosts with one: example, example-laptop",
        ),
        (&["example", "example-laptop"], 2, "unexpected argument"),
        (&["example", "--nope"], 2, "unexpected argument '--nope'"),
        (
            &["example", "--disk-size", "lots"],
            2,
            "--disk-size takes a size, such as 32G",
        ),
    ] {
        let sandbox = Sandbox::new();

        let output = sandbox.run(args, &[]);

        assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
        assert!(stderr(&output).contains(says), "{args:?}: {output:?}");
        assert_eq!(sandbox.calls(), "", "{args:?}");
        assert!(!sandbox.path("state").exists(), "{args:?}");
        assert_eq!(fs::read_dir(sandbox.path("run")).unwrap().count(), 0);
    }
}

#[test]
fn a_machine_without_kvm_is_refused_before_the_build() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["example"], &[("KVM_DEVICE", "/nowhere/kvm")]);

    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).starts_with("try-install: /nowhere/kvm is missing or not writable: "));
    assert_eq!(sandbox.calls(), "");
    assert!(!sandbox.path("state").exists());
}

#[test]
fn an_install_runs_these_commands_and_leaves_only_its_private_state() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["example"], &[]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let state = sandbox.state();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("try-install: example, state in {}\n", state.display())
    );
    let calls = sandbox.calls();
    let runtime = calls
        .lines()
        .find_map(|line| line.strip_prefix("  file=")?.strip_suffix("/swtpm.pid"))
        .unwrap()
        .to_owned();
    assert!(runtime.starts_with(&format!("{}/try-install.", sandbox.path("run").display())));
    insta::assert_snapshot!(
        calls
            .replace(&runtime, "[RUNTIME]")
            .replace(&sandbox.dir.path().display().to_string(), "[TMP]")
    );
    for private in ["", "swtpm"] {
        assert_eq!(mode(&state.join(private)), 0o700, "{private}");
    }
    for private in ["vars.fd", "disk.qcow2"] {
        assert_eq!(mode(&state.join(private)), 0o600, "{private}");
    }
    sandbox.assert_cleaned();
}

#[test]
fn without_a_host_the_guided_iso_starts_with_its_own_state() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&[], &[]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let build = "nix build --no-link --print-out-paths .#installer";
    assert_eq!(sandbox.calls().lines().next(), Some(build));
    let state = sandbox.path("state/try-install/guided-installer");
    assert!(state.join("disk.qcow2").exists());
}

#[test]
fn a_second_run_keeps_the_disk_and_variables_and_reset_starts_from_blank_ones() {
    let sandbox = Sandbox::new();
    sandbox.run(&["example"], &[]);
    let read = |name: &str| fs::read_to_string(sandbox.state().join(name)).unwrap();
    for name in ["disk.qcow2", "vars.fd", "swtpm/tpm2-00.permall"] {
        fs::write(sandbox.state().join(name), "installed").unwrap();
    }

    sandbox.run(&["example", "--disk-size", "8G"], &[]);
    assert_eq!(read("disk.qcow2"), "installed");
    assert_eq!(read("vars.fd"), "installed");

    sandbox.run(&["example", "--disk-size", "8G", "--reset"], &[]);
    assert_eq!(read("disk.qcow2"), "blank 8G\n");
    assert_eq!(read("vars.fd"), "blank variables");
    assert!(!sandbox.state().join("swtpm/tpm2-00.permall").exists());
}

#[test]
fn an_output_without_an_iso_leaves_the_state_alone_even_with_reset() {
    let sandbox = Sandbox::new();
    sandbox.run(&["example"], &[]);
    fs::remove_file(sandbox.path("out/iso/installer.iso")).unwrap();

    let output = sandbox.run(&["example", "--reset"], &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!(
            "try-install: no ISO in {}\n",
            sandbox.path("out/iso").display()
        )
    );
    assert!(sandbox.state().join("disk.qcow2").exists());
}

#[test]
fn a_failing_qemu_or_swtpm_forwards_its_code_and_is_cleaned_up() {
    for (variable, code) in [("QEMU_EXIT", 7), ("SWTPM_EXIT", 5)] {
        let sandbox = Sandbox::new();

        let output = sandbox.run(&["example"], &[(variable, &code.to_string())]);

        assert_eq!(output.status.code(), Some(code), "{variable}");
        assert_eq!(stderr(&output), "", "{variable}");
        sandbox.assert_cleaned();
    }
}

#[test]
fn a_killed_qemu_is_named_and_exits_128_plus_its_signal() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["example"], &[("QEMU_KILLED", "1")]);

    assert_eq!(output.status.code(), Some(137));
    assert_eq!(
        stderr(&output),
        "qemu-system-x86_64 was killed by signal 9\n"
    );
    sandbox.assert_cleaned();
}

#[test]
fn a_signal_during_the_vm_stops_qemu_and_swtpm_and_removes_the_runtime_dir() {
    for (signal, code) in [(Signal::TERM, 143), (Signal::INT, 130)] {
        let sandbox = Sandbox::new();
        let mut child = sandbox
            .command(&["example"])
            .env("QEMU_HANGS", "1")
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let qemu = sandbox.pid("qemu.pid");

        kill_process(Pid::from_child(&child), signal).unwrap();

        assert_eq!(exit_status(&mut child).code(), Some(code));
        assert!(is_gone(qemu), "qemu still runs");
        sandbox.assert_cleaned();
    }
}

#[test]
fn a_signal_while_waiting_for_swtpm_cleans_up_without_starting_qemu() {
    let sandbox = Sandbox::new();
    let mut child = sandbox
        .command(&["example"])
        .env("NO_SOCKET", "1")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    sandbox.pid("swtpm.pid");

    kill_process(Pid::from_child(&child), Signal::TERM).unwrap();

    assert_eq!(exit_status(&mut child).code(), Some(143));
    assert!(!sandbox.calls().contains("qemu\n"));
    sandbox.assert_cleaned();
}
