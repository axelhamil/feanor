#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods
)]

#[path = "../../forge/tests/common/mod.rs"]
mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

const FAKE_NIX: &str = r##"
side=head
case "$3" in git+file://*) side=base ;; esac

case "$*" in
"eval --impure --raw --expr builtins.currentSystem")
  printf x86_64-linux
  ;;
"eval --json .#ci.hosts.x86_64-linux")
  echo '["example","example-server"]'
  ;;
"eval --json git+file://"*"#nixosConfigurations --apply builtins.attrNames")
  if [ -n "${NO_HOST:-}" ]; then echo '["example"]'; else echo '["example","example-server"]'; fi
  ;;
"eval --raw "*"#nixosConfigurations."*" --apply "*'system.configurationRevision = lib.mkForce "pinned"'*)
  host=${3##*nixosConfigurations.}
  if [ "$side" = base ] && [ "${FAIL_BASE:-}" = "$host" ]; then
    echo "error: $host does not evaluate on the base" >&2
    exit 1
  fi
  if [ "$side" = head ] && [ "${FAIL_HEAD:-}" = "$host" ]; then
    echo "error: $host does not evaluate on this branch" >&2
    exit 1
  fi
  token=same
  [ "$side" = head ] && [ "${CHANGED:-}" = "$host" ] && token=moved
  printf '/nix/store/aaaa-%s-%s.drv' "$host" "$token"
  ;;
*)
  echo "unexpected nix call: $*" >&2
  exit 1
  ;;
esac
"##;

struct Sandbox {
    dir: tempfile::TempDir,
    envs: Vec<(&'static str, String)>,
}

impl Sandbox {
    fn new() -> Self {
        let sandbox = Self {
            dir: tempfile::tempdir().unwrap(),
            envs: Vec::new(),
        };
        fs::create_dir_all(sandbox.bin()).unwrap();
        fs::create_dir_all(sandbox.home()).unwrap();
        fs::create_dir_all(sandbox.repo()).unwrap();
        let shebang = format!("#!{}\n", common::find_program("bash").display());
        common::write_executable(&sandbox.bin().join("nix"), &(shebang + FAKE_NIX));
        symlink(common::find_program("git"), sandbox.bin().join("git")).unwrap();
        sandbox.git(&["init", "-q", "-b", "main"]);
        sandbox.commit("base", &[]);
        sandbox
    }

    fn bin(&self) -> PathBuf {
        self.dir.path().join("bin")
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    fn repo(&self) -> PathBuf {
        self.dir.path().join("repo path")
    }

    fn command(&self, program: &Path) -> Command {
        let mut command = common::sandboxed(program, &self.repo(), &self.bin(), &self.home());
        command.envs(IDENTITY);
        command
    }

    fn git(&self, args: &[&str]) -> String {
        let output = self
            .command(&self.bin().join("git"))
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, text: &str, messages: &[&str]) {
        let file = text.replace(' ', "-");
        fs::write(self.repo().join(&file), format!("{text}\n")).unwrap();
        self.git(&["add", &file]);
        let mut args = vec!["commit", "-q", "-m", text];
        for message in messages {
            args.extend(["-m", message]);
        }
        self.git(&args);
    }

    fn with(mut self, name: &'static str, value: &str) -> Self {
        self.envs.push((name, value.to_owned()));
        self
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(Path::new(env!("CARGO_BIN_EXE_forge-ci")))
            .envs(
                self.envs
                    .iter()
                    .map(|(name, value)| (*name, value.as_str())),
            )
            .arg("drv-unchanged")
            .args(args)
            .output()
            .unwrap()
    }
}

fn shown(output: &Output) -> String {
    let code = output
        .status
        .code()
        .map_or_else(|| "signal".to_owned(), |code| code.to_string());
    format!(
        "exit: {code}\n--- stdout\n{}",
        String::from_utf8_lossy(&output.stdout)
    )
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn every_host_unchanged_passes() {
    let sandbox = Sandbox::new();
    sandbox.commit("refactor", &[]);

    insta::assert_snapshot!("drv-unchanged", shown(&sandbox.run(&["HEAD~1"])));
}

#[test]
fn an_undeclared_change_fails_by_default() {
    let sandbox = Sandbox::new().with("CHANGED", "example");
    sandbox.commit("refactor", &[]);

    insta::assert_snapshot!("drv-undeclared", shown(&sandbox.run(&["HEAD~1"])));
}

#[test]
fn an_undeclared_change_fails_a_refactor_pr() {
    let sandbox = Sandbox::new()
        .with("CHANGED", "example")
        .with("PR_TITLE", "refactor(hosts)!: move the host files");
    sandbox.commit("refactor", &[]);

    let output = sandbox.run(&["HEAD~1"]);

    assert_eq!(output.status.code(), Some(1), "{}", shown(&output));
}

#[test]
fn an_undeclared_change_is_only_reported_on_another_pr() {
    let sandbox = Sandbox::new()
        .with("CHANGED", "example")
        .with("PR_TITLE", "chore: lock flake inputs");
    sandbox.commit("lock", &[]);

    insta::assert_snapshot!("drv-reported", shown(&sandbox.run(&["HEAD~1"])));
}

#[test]
fn a_change_declared_by_a_trailer_passes() {
    let sandbox = Sandbox::new().with("CHANGED", "example");
    sandbox.commit("refactor", &["Drv-change: moves the host files"]);

    insta::assert_snapshot!("drv-declared", shown(&sandbox.run(&["HEAD~1"])));
}

#[test]
fn a_new_host_is_a_change() {
    let sandbox = Sandbox::new().with("NO_HOST", "1");
    sandbox.commit("add a host", &[]);

    insta::assert_snapshot!("drv-new-host", shown(&sandbox.run(&["HEAD~1"])));
}

#[test]
fn a_host_that_does_not_evaluate_on_the_base_fails_any_pr() {
    let sandbox = Sandbox::new()
        .with("FAIL_BASE", "example-server")
        .with("PR_TITLE", "feat: add a feature");
    sandbox.commit("feature", &[]);

    let output = sandbox.run(&["HEAD~1"]);

    insta::assert_snapshot!("drv-base-fails", shown(&output));
    assert!(stderr(&output).contains("example-server does not evaluate on the base"));
}

#[test]
fn a_host_that_does_not_evaluate_on_the_branch_fails_any_pr() {
    let sandbox = Sandbox::new()
        .with("FAIL_HEAD", "example")
        .with("PR_TITLE", "feat: add a feature");
    sandbox.commit("feature", &[]);

    let output = sandbox.run(&["HEAD~1"]);

    insta::assert_snapshot!("drv-head-fails", shown(&output));
    assert!(stderr(&output).contains("example does not evaluate on this branch"));
}

#[test]
fn on_a_merge_commit_only_the_trailers_of_the_pr_count() {
    let sandbox = Sandbox::new()
        .with("CHANGED", "example")
        .with("PR_TITLE", "refactor: move the host files");
    sandbox.git(&["checkout", "-q", "-b", "pr"]);
    sandbox.commit("refactor", &["Drv-change: moves the host files"]);
    sandbox.git(&["checkout", "-q", "main"]);
    sandbox.commit("moved base", &[]);
    sandbox.git(&["merge", "-q", "--no-ff", "-m", "merge", "pr"]);

    let declared = sandbox.run(&["HEAD^1", "--commits", "HEAD^1..HEAD^2"]);
    assert_eq!(declared.status.code(), Some(0), "{}", shown(&declared));
    assert!(shown(&declared).contains("Declared: moves the host files"));

    let base_only = sandbox.run(&["HEAD^1", "--commits", "HEAD~2..HEAD^1"]);
    assert_eq!(base_only.status.code(), Some(1), "{}", shown(&base_only));
}

#[test]
fn a_base_that_is_not_a_commit_is_an_error() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["nowhere"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("drv-unchanged: nowhere is not a commit"));
}
