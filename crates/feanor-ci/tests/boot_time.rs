#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use feanor_testkit::FakeBin;
use feanor_testkit::sandbox::sandboxed;

const HOSTS: &str =
    r#"{"aarch64-linux":["example-pi"],"x86_64-linux":["example-server","example","no-vm"]}"#;
const CHECKS: &str = r#"{"example":["example-toplevel","example-boots"],"example-pi":["example-pi-boots"],"example-server":["example-server-boots"],"no-vm":["no-vm-toplevel"]}"#;

const FAKE_NIX: &str = r#"
echo "$*" >>"$CALLS"
case "$*" in
"eval --json flake#ci.hosts")
  [ -z "${HOSTS_FAIL:-}" ] || exit "$HOSTS_FAIL"
  printf '%s' "$HOSTS"
  ;;
"eval --json flake#ci.hostChecks") printf '%s' "$CHECKS" ;;
"build --no-link --print-out-paths --max-jobs 0 flake#checks."*)
  check=${6##*.}
  echo "nix says something about $check" >&2
  [ -d "$STORE/$check" ] || exit 1
  echo "$STORE/$check"
  ;;
*) exit 1 ;;
esac
"#;

struct Sandbox {
    dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Self {
        let sandbox = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        FakeBin::under(sandbox.dir.path()).bash("nix", FAKE_NIX);
        sandbox
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn cached(self, check: &str, record: Option<&str>) -> Self {
        let out = self.path("store").join(check);
        fs::create_dir_all(&out).unwrap();
        if let Some(record) = record {
            fs::write(out.join("boot-time.json"), record).unwrap();
        }
        self
    }

    fn run(&self, envs: &[(&str, &str)]) -> Output {
        sandboxed(
            Path::new(env!("CARGO_BIN_EXE_feanor-ci")),
            self.dir.path(),
            &self.path("bin"),
            self.dir.path(),
        )
        .env("CALLS", self.path("calls"))
        .env("STORE", self.path("store"))
        .env("HOSTS", HOSTS)
        .env("CHECKS", CHECKS)
        .envs(envs.iter().copied())
        .args(["boot-time", "flake", "results/base"])
        .output()
        .unwrap()
    }

    fn recorded(&self) -> String {
        fs::read_to_string(self.path("results/base/boot-time.json")).unwrap()
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn the_file_keeps_host_order_and_numbers_as_recorded() {
    let sandbox = Sandbox::new()
        .cached(
            "example-pi-boots",
            Some(r#"{"userspace":2.10,"total":6.84,"kernel":1}"#),
        )
        .cached(
            "example-server-boots",
            Some(r#"{"total":12,"userspace":3.5}"#),
        )
        .cached("example-boots", Some(r#"{"total":7.25}"#));

    let output = sandbox.run(&[]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(text(&output.stderr), "");
    assert_eq!(
        sandbox.recorded(),
        r#"{
  "example-pi": {
    "total": 6.84,
    "userspace": 2.1
  },
  "example-server": {
    "total": 12,
    "userspace": 3.5
  },
  "example": {
    "total": 7.25,
    "userspace": null
  }
}
"#
    );
    assert_eq!(text(&output.stdout), sandbox.recorded());
    let calls = fs::read_to_string(sandbox.path("calls")).unwrap();
    assert_eq!(
        calls.lines().collect::<Vec<_>>(),
        [
            "eval --json flake#ci.hosts",
            "eval --json flake#ci.hostChecks",
            "build --no-link --print-out-paths --max-jobs 0 flake#checks.aarch64-linux.example-pi-boots",
            "build --no-link --print-out-paths --max-jobs 0 flake#checks.x86_64-linux.example-server-boots",
            "build --no-link --print-out-paths --max-jobs 0 flake#checks.x86_64-linux.example-boots",
        ]
    );
}

#[test]
fn a_host_not_cached_or_without_record_is_named_on_stderr() {
    let sandbox = Sandbox::new()
        .cached("example-server-boots", None)
        .cached("example-boots", Some(r#"{"total":1,"userspace":1}"#));

    let output = sandbox.run(&[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stderr),
        "example-pi: not in the binary cache\nexample-server: the boot test recorded no boot time\n"
    );
    assert!(sandbox.recorded().starts_with("{\n  \"example\": {"));
}

#[test]
fn no_boot_test_writes_an_empty_object() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&[("CHECKS", "{}")]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(sandbox.recorded(), "{}\n");
    assert_eq!(text(&output.stdout), "{}\n");
}

#[test]
fn a_failed_evaluation_forwards_nix_code_after_creating_the_out_dir() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&[("HOSTS_FAIL", "7")]);

    assert_eq!(output.status.code(), Some(7));
    assert_eq!(
        text(&output.stderr),
        "ci-boot-time: cannot evaluate flake#ci.hosts\n"
    );
    assert!(sandbox.path("results/base").is_dir());
    assert!(!sandbox.path("results/base/boot-time.json").exists());
}

#[test]
fn a_malformed_record_fails_after_writing_the_previous_hosts() {
    let sandbox = Sandbox::new()
        .cached(
            "example-pi-boots",
            Some(r#"{"total":6.84,"userspace":2.1}"#),
        )
        .cached("example-server-boots", Some("{"))
        .cached("example-boots", Some(r#"{"total":1,"userspace":1}"#));

    let output = sandbox.run(&[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(text(&output.stdout), "");
    assert!(
        text(&output.stderr).starts_with("ci-boot-time: the boot time of example-server is not"),
        "{output:?}"
    );
    assert!(sandbox.recorded().contains("example-pi"));
    assert!(!sandbox.recorded().contains("\"example\""));
}

#[test]
fn a_nix_that_cannot_run_is_named_on_its_own_line() {
    let sandbox = Sandbox::new();
    fs::remove_file(sandbox.path("bin/nix")).unwrap();

    let output = sandbox.run(&[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stderr),
        "cannot run nix: No such file or directory (os error 2)\nci-boot-time: cannot evaluate flake#ci.hosts\n"
    );
}
