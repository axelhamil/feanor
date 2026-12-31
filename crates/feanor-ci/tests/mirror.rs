#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use feanor_testkit::FakeBin;
use feanor_testkit::sandbox::sandboxed;

const TOKEN: &str = "s3cr3t-token";
const ENCODED: &str = "eC1hY2Nlc3MtdG9rZW46czNjcjN0LXRva2Vu";
const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

struct Sandbox {
    dir: tempfile::TempDir,
    first: String,
    second: String,
}

impl Sandbox {
    fn new() -> Self {
        let mut sandbox = Self {
            dir: tempfile::tempdir().unwrap(),
            first: String::new(),
            second: String::new(),
        };
        FakeBin::under(sandbox.dir.path()).real("git");
        fs::write(
            sandbox.path(".gitconfig"),
            "[init]\n\tdefaultBranch = main\n[advice]\n\tdetachedHead = false\n",
        )
        .unwrap();
        for bare in ["fork.git", "mirror.git"] {
            sandbox.git(".", &["init", "-q", "--bare", bare]);
        }
        sandbox.git(".", &["clone", "-q", "fork.git", "source"]);
        sandbox.first = sandbox.commit("A");
        sandbox.second = sandbox.commit("B");
        let (first, second) = (&sandbox.first, &sandbox.second);
        sandbox.push(&[
            "main",
            &format!("{first}:refs/heads/deploy/example"),
            &format!("{first}:refs/heads/deploy/old"),
            &format!("{second}:refs/heads/develop"),
        ]);
        sandbox
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn command(&self, program: &Path, dir: &str) -> Command {
        let mut command = sandboxed(program, &self.path(dir), &self.path("bin"), self.dir.path());
        command.envs(IDENTITY).env("GIT_TERMINAL_PROMPT", "0");
        command
    }

    fn git(&self, dir: &str, args: &[&str]) -> String {
        let output = self
            .command(&self.path("bin/git"), dir)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, text: &str) -> String {
        fs::write(self.path("source/file"), text).unwrap();
        self.git("source", &["add", "file"]);
        self.git("source", &["commit", "-q", "-m", text]);
        self.git("source", &["rev-parse", "HEAD"])
    }

    fn push(&self, refspecs: &[&str]) {
        self.git("source", &[&["push", "-q", "origin"], refspecs].concat());
    }

    fn mirrored(&self, branch: &str) -> String {
        let name = format!("refs/heads/{branch}");
        self.git(
            "mirror.git",
            &["for-each-ref", "--format=%(objectname)", &name],
        )
    }

    fn file_mirror(&self) -> String {
        format!("file://{}", self.path("mirror.git").display())
    }

    fn mirror(&self, url: &str, token: Option<&str>) -> Output {
        let checkout = self.path("run");
        if checkout.exists() {
            fs::remove_dir_all(&checkout).unwrap();
        }
        self.git(".", &["clone", "-q", "fork.git", "run"]);
        self.command(Path::new(env!("CARGO_BIN_EXE_feanor-ci")), "run")
            .envs(token.map(|token| ("MIRROR_TOKEN", token)))
            .args(["mirror", url])
            .output()
            .unwrap()
    }
}

fn shown(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_no_token(output: &Output) {
    let shown = shown(output);
    assert!(!shown.contains(TOKEN), "{shown}");
    assert!(!shown.contains(ENCODED), "{shown}");
}

fn capture_authorization() -> (String, Receiver<Option<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/alice/nixos.git", listener.local_addr().unwrap());
    let (sender, seen) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let header = BufReader::new(&stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|line| !line.is_empty())
                .find_map(|line| line.strip_prefix("Authorization: ").map(str::to_owned));
            stream
                .write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .unwrap();
            if sender.send(header).is_err() {
                return;
            }
        }
    });
    (url, seen)
}

#[test]
fn mirrors_main_and_deploy_branches_only() {
    let sandbox = Sandbox::new();

    let output = sandbox.mirror(&sandbox.file_mirror(), Some(TOKEN));

    assert_eq!(output.status.code(), Some(0), "{}", shown(&output));
    assert_eq!(sandbox.mirrored("main"), sandbox.second);
    assert_eq!(sandbox.mirrored("deploy/example"), sandbox.first);
    assert_eq!(sandbox.mirrored("deploy/old"), sandbox.first);
    assert_eq!(sandbox.mirrored("develop"), "");
    assert_no_token(&output);
}

#[test]
fn prunes_deploy_branches_only() {
    let sandbox = Sandbox::new();
    let (first, second) = (&sandbox.first, &sandbox.second);
    sandbox.mirror(&sandbox.file_mirror(), None);
    for branch in ["refs/heads/deploy/mirror-only", "refs/heads/feature"] {
        sandbox.git("mirror.git", &["update-ref", branch, first]);
    }
    sandbox.push(&[":deploy/old", &format!("{second}:refs/heads/deploy/server")]);

    let output = sandbox.mirror(&sandbox.file_mirror(), None);

    assert_eq!(output.status.code(), Some(0), "{}", shown(&output));
    assert_eq!(sandbox.mirrored("deploy/old"), "");
    assert_eq!(sandbox.mirrored("deploy/mirror-only"), "");
    assert_eq!(&sandbox.mirrored("feature"), first);
    assert_eq!(&sandbox.mirrored("deploy/server"), second);
}

#[test]
fn a_diverged_main_fails_without_force_and_deploy_still_moves() {
    let sandbox = Sandbox::new();
    sandbox.mirror(&sandbox.file_mirror(), None);
    sandbox.git("source", &["checkout", "-q", "--orphan", "elsewhere"]);
    let elsewhere = sandbox.commit("C");
    sandbox.push(&[&format!("+{elsewhere}:refs/heads/deploy/example")]);
    let diverged = format!("+{elsewhere}:refs/heads/main");
    sandbox.git("source", &["push", "-q", "../mirror.git", &diverged]);

    let output = sandbox.mirror(&sandbox.file_mirror(), None);

    assert_eq!(output.status.code(), Some(1), "{}", shown(&output));
    assert_eq!(sandbox.mirrored("main"), elsewhere);
    assert_eq!(sandbox.mirrored("deploy/example"), elsewhere);
}

#[test]
fn the_token_goes_to_the_mirror_as_a_header_and_never_shows_when_the_push_fails() {
    let sandbox = Sandbox::new();
    let (url, seen) = capture_authorization();

    let output = sandbox.mirror(&url, Some(TOKEN));

    assert_eq!(output.status.code(), Some(128), "{}", shown(&output));
    assert_eq!(seen.recv().unwrap(), Some(format!("Basic {ENCODED}")));
    assert_no_token(&output);
}

#[test]
fn sends_no_header_without_a_token() {
    let sandbox = Sandbox::new();
    for token in [None, Some("")] {
        let (url, seen) = capture_authorization();

        sandbox.mirror(&url, token);

        assert_eq!(seen.recv().unwrap(), None, "{token:?}");
    }
}
