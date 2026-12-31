#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use feanor_testkit::FakeBin;
use feanor_testkit::sandbox::sandboxed;

const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

const NOT_BUILT: &str = "### Closure diff (x86_64-linux)

Not built: it needs a kernel that is not in the binary cache yet, and PRs never compile one. The push to `develop` after the merge builds and caches it.
";

const FAKE_NIX: &str = r#"
echo "nix $*" >>"$CALLS"
case "$*" in
"eval --impure --raw --expr builtins.currentSystem") printf x86_64-linux ;;
"eval --json .#ci.hosts.x86_64-linux") echo '["example","example-server"]' ;;
"eval --json git+file://"*'#nixosConfigurations --apply hosts: hosts ? "example"') echo true ;;
"eval --json git+file://"*'#nixosConfigurations --apply hosts: hosts ? "example-server"') echo false ;;
"build --no-link --print-out-paths .#nixosConfigurations."*)
  [ -z "${BUILD_FAIL:-}" ] || exit "$BUILD_FAIL"
  [ -z "${BUILD_KILL:-}" ] || kill -s "$BUILD_KILL" $$
  echo /nix/store/after
  ;;
"build --no-link --print-out-paths git+file://"*) echo /nix/store/before ;;
*) exit 1 ;;
esac
"#;

const FAKE_NVD: &str = r#"
echo "nvd $*" >>"$CALLS"
echo "<<< $2"
echo ">>> $3"
exit "${NVD_FAIL:-0}"
"#;

struct Sandbox {
    dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Self {
        let sandbox = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        fs::create_dir(sandbox.path("repo")).unwrap();
        FakeBin::under(sandbox.dir.path())
            .bash("nix", FAKE_NIX)
            .bash("nvd", FAKE_NVD)
            .real("git");
        sandbox.git(&["init", "-q", "-b", "main"]);
        sandbox.git(&["commit", "-q", "--allow-empty", "-m", "base"]);
        sandbox
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn command(&self, program: &Path) -> Command {
        let mut command = sandboxed(
            program,
            &self.path("repo"),
            &self.path("bin"),
            self.dir.path(),
        );
        command.envs(IDENTITY).env("CALLS", self.path("calls"));
        command
    }

    fn git(&self, args: &[&str]) -> String {
        let output = self
            .command(&self.path("bin/git"))
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn run(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        self.run_into(Stdio::piped(), args, envs)
    }

    fn run_into(&self, stdout: Stdio, args: &[&str], envs: &[(&str, &str)]) -> Output {
        self.command(Path::new(env!("CARGO_BIN_EXE_feanor-ci")))
            .envs(envs.iter().copied())
            .arg("closure-diff")
            .args(args)
            .stdout(stdout)
            .output()
            .unwrap()
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.path("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn no_build_prints_the_header_and_the_reason() {
    for (args, envs) in [
        (&["main", "--no-build"][..], &[][..]),
        (&["main"], &[("BUILD", "false")]),
    ] {
        let sandbox = Sandbox::new();

        let output = sandbox.run(args, envs);

        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(stdout(&output), NOT_BUILT);
        assert_eq!(
            sandbox.calls(),
            ["nix eval --impure --raw --expr builtins.currentSystem"]
        );
    }
}

#[test]
fn a_known_host_gets_its_nvd_diff_and_a_new_one_says_so() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["main"], &[("BUILD", "true")]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        stdout(&output),
        "### Closure diff (x86_64-linux)

#### example
```
<<< /nix/store/before
>>> /nix/store/after
```

#### example-server
```
new host
```
"
    );
    let base = format!(
        "git+file://{}?rev={}",
        sandbox.path("repo").canonicalize().unwrap().display(),
        sandbox.git(&["rev-parse", "main"])
    );
    let toplevel = |flake: &str, host: &str| {
        format!(
            "nix build --no-link --print-out-paths {flake}#nixosConfigurations.{host}.config.system.build.toplevel"
        )
    };
    let has_host = |host: &str| {
        format!("nix eval --json {base}#nixosConfigurations --apply hosts: hosts ? \"{host}\"")
    };
    assert_eq!(
        sandbox.calls(),
        [
            "nix eval --impure --raw --expr builtins.currentSystem".to_owned(),
            "nix eval --json .#ci.hosts.x86_64-linux".to_owned(),
            toplevel(".", "example"),
            has_host("example"),
            toplevel(&base, "example"),
            "nvd diff /nix/store/before /nix/store/after".to_owned(),
            toplevel(".", "example-server"),
            has_host("example-server"),
        ]
    );
}

#[test]
fn an_unknown_revision_forwards_git_code() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["nowhere"], &[]);

    assert_eq!(output.status.code(), Some(128));
    assert_eq!(stdout(&output), "");
    assert_eq!(sandbox.calls(), Vec::<String>::new());
}

#[test]
fn a_failing_build_stops_with_its_code_before_the_host() {
    let output = Sandbox::new().run(&["main"], &[("BUILD_FAIL", "102")]);

    assert_eq!(output.status.code(), Some(102));
    assert_eq!(stdout(&output), "### Closure diff (x86_64-linux)\n");
}

#[test]
fn a_failing_nvd_stops_with_its_code_after_the_open_fence() {
    let output = Sandbox::new().run(&["main"], &[("NVD_FAIL", "3")]);

    assert_eq!(output.status.code(), Some(3));
    assert!(stdout(&output).ends_with("```\n<<< /nix/store/before\n>>> /nix/store/after\n"));
}

#[test]
fn a_killed_build_exits_128_plus_the_signal_and_names_it() {
    let output = Sandbox::new().run(&["main"], &[("BUILD_KILL", "KILL")]);

    assert_eq!(output.status.code(), Some(137));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "nix was killed by signal 9\n"
    );
}

#[test]
fn a_report_that_cannot_be_written_is_an_error() {
    let full = File::options().write(true).open("/dev/full").unwrap();

    let output = Sandbox::new().run_into(full.into(), &["main", "--no-build"], &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "closure-diff: cannot write the report: No space left on device (os error 28)\n"
    );
}

#[test]
fn a_revision_with_spaces_is_accepted_as_git_does() {
    let output = Sandbox::new().run(&["HEAD@{1 second ago}", "--no-build"], &[]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(stdout(&output), NOT_BUILT);
}
