#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods
)]

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use fancy_regex::Regex;
use feanor_testkit::FakeBin;
use feanor_testkit::sandbox::sandboxed;
use tempfile::TempDir;

const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../feanor-init/tests/fixtures/init"
);

struct Fork {
    dir: TempDir,
    root: PathBuf,
    home: PathBuf,
    runtime: PathBuf,
    bin: PathBuf,
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

impl Fork {
    fn new() -> Self {
        Self::named(OsStr::new("fork"))
    }

    fn named(name: &OsStr) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(name);
        let home = dir.path().join("home");
        let runtime = dir.path().join("runtime");
        let bin = dir.path().join("bin");
        copy_tree(Path::new(FIXTURES), &root);
        for made in [&home, &runtime] {
            fs::create_dir_all(made).unwrap();
        }
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
        FakeBin::under(dir.path()).real("git").real("ssh-keygen");
        let fork = Self {
            dir,
            root,
            home,
            runtime,
            bin,
        };
        fork.git(&["init", "-q"]);
        fork.git(&["add", "-A"]);
        fork.git(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "-q",
            "-m",
            "fork",
        ]);
        fork
    }

    fn with_origin(origin: &str) -> Self {
        let fork = Self::new();
        fork.git(&["remote", "add", "origin", origin]);
        fork
    }

    fn command(&self, program: &Path) -> Command {
        let mut command = sandboxed(program, &self.root, &self.bin, &self.home);
        command
            .env("TMPDIR", self.dir.path())
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .stdin(Stdio::null());
        command
    }

    fn git(&self, args: &[&str]) -> String {
        let output = self
            .command(&self.bin.join("git"))
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn init(&self, args: &[&str]) -> Output {
        self.command(Path::new(env!("CARGO_BIN_EXE_feanor")))
            .arg("init")
            .args(args)
            .output()
            .unwrap()
    }

    fn initialised(&self, args: &[&str]) -> String {
        let output = self.init(args);
        assert!(output.status.success(), "init {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn refuses(&self, expected: &str, args: &[&str]) {
        let output = self.init(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "init {args:?}: {stderr}");
        assert!(
            stderr.contains(expected),
            "init {args:?} failed with: {stderr}"
        );
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.root.join(relative)).unwrap()
    }

    fn exists(&self, relative: &str) -> bool {
        self.root.join(relative).exists()
    }

    fn status(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .git(&["status", "--porcelain", "--no-renames"])
            .lines()
            .map(str::to_owned)
            .collect();
        lines.sort();
        lines
    }
}

fn has_line(text: &str, pattern: &str) -> bool {
    let regex = Regex::new(&format!("^(?:{pattern})$")).unwrap();
    text.lines().any(|line| regex.is_match(line).unwrap())
}

fn assert_lines(fork: &Fork, file: &str, patterns: &[&str]) {
    let text = fork.read(file);
    for pattern in patterns {
        assert!(
            has_line(&text, pattern),
            "{file} has no line matching: {pattern}\n{text}"
        );
    }
}

fn signer(text: &str) -> Option<String> {
    let line = text
        .lines()
        .skip_while(|line| *line != "  update.signers = [")
        .nth(1)?;
    let regex = Regex::new(r#"^    "(ssh-ed25519 [A-Za-z0-9+/]*=* deploy)"$"#).unwrap();
    let captures = regex.captures(line).ok()??;
    Some(captures.get(1)?.as_str().to_owned())
}

const DESKTOP: [&str; 16] = [
    "--yes",
    "--host",
    "my-box",
    "--login",
    "bob",
    "--full-name",
    "Bob \"the\" Builder ${x}",
    "--email",
    "bob@example.net",
    "--time-zone",
    "Europe/Paris",
    "--keyboard",
    "fr",
    "--locale",
    "fr_FR.UTF-8",
    "--keep-pi",
];

#[test]
fn a_fork_gets_its_host_person_and_signing_key_and_loses_the_examples() {
    let fork = Fork::new();
    fork.initialised(&DESKTOP);

    let host = "hosts/my-box/default.nix";
    assert_lines(
        &fork,
        host,
        &[
            r#"  nixpkgs\.hostPlatform = "x86_64-linux";.*"#,
            r"    feanor\.profiles\.desktop # .*",
            r"    # feanor\.profiles\.laptop # .*",
            r"    feanor\.features\.disk # .*",
            r"    feanor\.features\.auto-upgrade # .*",
            r"    # feanor\.features\.fido2 # .*",
            r"    feanor\.hardware\.nvidia # .*",
            r"    feanor\.apps\.firefox # .*",
            r"    feanor\.users\.bob",
            r#"  time\.timeZone = "Europe/Paris";.*"#,
            r#"  i18n\.defaultLocale = "fr_FR\.UTF-8";.*"#,
            r#"  services\.xserver\.xkb\.layout = "fr";.*"#,
            r#"  console\.keyMap = "fr";.*"#,
            r#"  update\.flake = "/home/bob/nixos";"#,
            r#"  # update\.mirrors = \[ "https://codeberg.org/bob/nixos.git" \]; # .*"#,
            r"  update\.signers = \[.*",
        ],
    );
    assert!(
        !fork.read(host).contains("alice"),
        "{host} still names alice"
    );
    let pi = "hosts/example-pi/default.nix";
    assert!(
        fork.read(pi)
            .lines()
            .any(|line| line == "    feanor.users.bob")
    );

    let person = "users/bob/default.nix";
    assert_lines(
        &fork,
        person,
        &[
            r"  users\.users\.bob = \{",
            r"  home-manager\.users\.bob = \{",
            r#"    description = "Bob \\"the\\" Builder \\\$\{x\}";.*"#,
            r#"      name = "Bob \\"the\\" Builder \\\$\{x\}";.*"#,
            r#"      email = "bob@example\.net";.*"#,
        ],
    );
    assert!(!fork.read(person).contains("alice"));
    assert!(!fork.exists("users/alice"));
    assert!(!fork.exists("hosts/example"));
    assert!(!fork.exists("hosts/example-server"));
    assert!(fork.exists(pi));
    assert_eq!(
        fork.status(),
        [
            "A  hosts/my-box/default.nix",
            "A  users/bob/default.nix",
            "D  hosts/example-server/default.nix",
            "D  hosts/example/default.nix",
            "D  users/alice/default.nix",
            "M  README.md",
            "M  hosts/default.nix",
            "M  hosts/example-pi/default.nix",
            "M  users/default.nix",
        ]
    );

    fork.refuses(
        "hosts/example/default.nix is missing: init starts from the example host, which a previous run already replaced",
        &[
            "--yes",
            "--host",
            "other",
            "--login",
            "bob",
            "--full-name",
            "Bob",
            "--email",
            "",
        ],
    );
}

#[test]
fn the_private_key_stays_outside_the_fork_readable_by_its_owner_and_matches_the_signers() {
    let fork = Fork::new();
    let printed = fork.initialised(&DESKTOP);

    let signing_key = signer(&fork.read("hosts/my-box/default.nix"))
        .expect("the host holds no deploy signing key");
    let pi = "hosts/example-pi/default.nix";
    assert_eq!(
        signer(&fork.read(pi)).as_deref(),
        Some(signing_key.as_str())
    );

    let command = Regex::new(
        r"^  gh secret set DEPLOY_SIGNING_KEY --env deploy < ([^ ]+) && shred -u ([^ ]+)$",
    )
    .unwrap();
    let (stored, shredded) = printed
        .lines()
        .find_map(|line| {
            let captures = command.captures(line).ok()??;
            Some((captures[1].to_owned(), captures[2].to_owned()))
        })
        .unwrap_or_else(|| panic!("init does not print the command storing the key: {printed}"));
    assert_eq!(stored, shredded);
    let key_file = PathBuf::from(&stored);
    assert!(key_file.starts_with(&fork.runtime), "{stored}");
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&key_file), 0o600);
    assert_eq!(mode(key_file.parent().unwrap()), 0o700);
    assert!(!key_file.with_extension("pub").exists());
    assert!(
        printed
            .lines()
            .filter(|line| !line.starts_with("  gh secret set"))
            .any(|line| line.ends_with(&format!("shred -u {stored}"))),
        "init does not print the way through the GitHub web page: {printed}"
    );
    assert!(!printed.contains("PRIVATE KEY"));

    let public = fork
        .command(&fork.bin.join("ssh-keygen"))
        .args(["-y", "-f", &stored])
        .output()
        .unwrap();
    let public = String::from_utf8(public.stdout).unwrap();
    let public: Vec<&str> = public.split_whitespace().take(2).collect();
    assert_eq!(format!("{} deploy", public.join(" ")), signing_key);
    let key_line = fs::read_to_string(&key_file)
        .unwrap()
        .lines()
        .nth(1)
        .unwrap()
        .to_owned();
    for entry in walkdir::WalkDir::new(&fork.root)
        .into_iter()
        .filter_entry(|entry| entry.file_name() != ".git")
        .flatten()
        .filter(|entry| entry.file_type().is_file())
    {
        let text = fs::read(entry.path()).unwrap();
        assert!(
            !String::from_utf8_lossy(&text).contains(&key_line),
            "{} holds the private key",
            entry.path().display()
        );
    }
    let staged = fork
        .command(&fork.bin.join("git"))
        .args(["grep", "--cached", "-qF", "--", &key_line])
        .status()
        .unwrap();
    assert!(!staged.success(), "the private key is staged");
}

#[test]
fn refused_answers_leave_the_checkout_untouched() {
    let fork = Fork::new();
    let base = ["--yes", "--full-name", "Bob", "--email", ""];
    let with =
        |extra: &[&'static str]| -> Vec<&str> { base.iter().chain(extra).copied().collect() };

    fork.refuses(
        "--host: hosts/example-server already exists: pick another host name, init never overwrites a host",
        &with(&["--host", "example-server", "--login", "bob", "--keep-server"]),
    );
    fork.refuses("1 to 63", &with(&["--host", "-bad", "--login", "bob"]));
    fork.refuses("--login is required with --yes", &with(&["--host", "box"]));
    fork.refuses(
        "--email is required with --yes (--email '' for none)",
        &[
            "--yes",
            "--host",
            "box",
            "--login",
            "bob",
            "--full-name",
            "Bob",
        ],
    );
    fork.refuses(
        "--example: the example is one of: example example-server example-pi",
        &with(&["--host", "box", "--login", "bob", "--example", "nope"]),
    );
    fs::create_dir_all(fork.root.join("users/carol")).unwrap();
    fork.refuses(
        "users/carol already exists",
        &with(&["--host", "box", "--login", "carol"]),
    );
    fs::remove_dir(fork.root.join("users/carol")).unwrap();

    assert!(fork.status().is_empty(), "{:?}", fork.status());
    assert_eq!(fs::read_dir(&fork.runtime).unwrap().count(), 0);
}

#[test]
fn usage_errors_exit_2_and_help_exits_0() {
    let fork = Fork::new();

    let unknown = fork.init(&["--yes", "--hostname", "box"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&unknown.stderr),
        "feanor init: unknown option --hostname (see --help)\n"
    );

    let missing = fork.init(&["--host"]);
    assert_eq!(missing.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&missing.stderr),
        "feanor init: --host needs a value\n"
    );

    let help = fork.init(&["--help"]);
    assert!(help.status.success());
    assert!(
        String::from_utf8_lossy(&help.stdout).starts_with("Usage: nix run .#init -- [options]")
    );
    assert_eq!(fork.status(), Vec::<String>::new());
}

#[test]
fn outside_a_git_checkout_init_says_where_to_run_it() {
    let fork = Fork::new();
    let outside = fork.home.clone();

    let output = fork
        .command(Path::new(env!("CARGO_BIN_EXE_feanor")))
        .current_dir(outside)
        .args(["init", "--yes"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "feanor init: run it inside a git checkout of your fork\n"
    );
}

#[test]
fn an_aarch64_fork_copies_the_pi_and_gets_a_key_of_its_own() {
    let desktop = Fork::new();
    desktop.initialised(&DESKTOP);
    let desktop_key = signer(&desktop.read("hosts/my-box/default.nix"));

    let fork = Fork::new();
    fork.initialised(&[
        "--yes",
        "--host",
        "pi-box",
        "--system",
        "aarch64-linux",
        "--login",
        "bob",
        "--full-name",
        "Bob",
        "--email",
        "",
    ]);

    let host = "hosts/pi-box/default.nix";
    let key = signer(&fork.read(host));
    assert!(key.is_some() && key != desktop_key);
    assert_lines(
        &fork,
        host,
        &[
            r#"  nixpkgs\.hostPlatform = "aarch64-linux";.*"#,
            r"    feanor\.profiles\.pi # .*",
            r"    feanor\.hardware\.raspberry-pi-5 # .*",
            r"    feanor\.users\.bob",
            r#"  time\.timeZone = ".+";.*"#,
            r#"  # update\.flake = "github:bob/nixos";"#,
        ],
    );
    assert_lines(
        &fork,
        "users/bob/default.nix",
        &[r#"      # email = "bob@example\.org";.*"#],
    );
    assert!(!fork.exists("hosts/example-pi"));
}

#[test]
fn nix_keywords_are_quoted_and_the_readme_points_at_the_new_host_and_person() {
    let fork = Fork::new();
    fork.initialised(&[
        "--yes",
        "--host",
        "rec",
        "--login",
        "in",
        "--full-name",
        "In",
        "--email",
        "",
    ]);

    assert_lines(
        &fork,
        "hosts/rec/default.nix",
        &[
            r#"    feanor\.users\."in""#,
            r#"  # users\.users\."in"\.extraGroups = .*"#,
        ],
    );
    assert_lines(
        &fork,
        "users/in/default.nix",
        &[
            r#"  users\.users\."in" = \{"#,
            r#"  home-manager\.users\."in" = \{"#,
            r#".* by importing .feanor\.users\."in".*"#,
        ],
    );
    assert_lines(&fork, "hosts/default.nix", &[r#"  "rec" = \./rec;"#]);
    assert_lines(&fork, "users/default.nix", &[r#"  "in" = \./in;"#]);
    let readme = fork.read("README.md");
    assert!(readme.contains("Your [`rec`](hosts/rec/default.nix) host"));
    assert!(readme.contains("[`users/in/default.nix`](users/in/default.nix)"));
}

#[test]
fn keeping_alice_keeps_her_account_on_the_kept_server() {
    let fork = Fork::new();
    fork.initialised(&[
        "--yes",
        "--host",
        "keeps-alice",
        "--login",
        "alice",
        "--full-name",
        "Alice Fork",
        "--email",
        "",
        "--keep-server",
    ]);

    assert_lines(
        &fork,
        "users/alice/default.nix",
        &[r#"    description = "Alice Fork";.*"#],
    );
    assert_lines(
        &fork,
        "hosts/example-server/default.nix",
        &[
            r"    feanor\.users\.alice",
            r"    # feanor\.features\.auto-upgrade # .*",
            r#"  # update\.flake = "github:alice/nixos";"#,
        ],
    );
}

#[test]
fn a_server_copy_follows_the_fork_like_a_kept_example() {
    let args = [
        "--yes",
        "--host",
        "box",
        "--example",
        "example-server",
        "--login",
        "bob",
        "--full-name",
        "Bob",
        "--email",
        "",
    ];
    let host = "hosts/box/default.nix";

    let alone = Fork::new();
    alone.initialised(&args);
    assert_lines(
        &alone,
        host,
        &[
            r"    feanor\.profiles\.server # .*",
            r"    # feanor\.features\.auto-upgrade # .*",
            r#"  # update\.flake = "github:bob/nixos";"#,
        ],
    );

    let published = Fork::with_origin("git@github.com:bob/my-nixos.git");
    published.initialised(&args);
    assert_lines(
        &published,
        host,
        &[
            r"    feanor\.features\.auto-upgrade # .*",
            r#"  update\.flake = "github:bob/my-nixos";"#,
        ],
    );
}

fn kept_flake(origin: &str) -> Fork {
    let fork = Fork::with_origin(origin);
    fork.initialised(&[
        "--yes",
        "--host",
        "box",
        "--login",
        "bob",
        "--full-name",
        "Bob",
        "--email",
        "",
        "--keep-server",
        "--keep-pi",
    ]);
    fork
}

const SERVER: &str = "hosts/example-server/default.nix";

#[test]
fn the_guided_installer_of_a_fork_points_its_machines_at_the_fork() {
    let upstream = "https://github.com/axelhamil/feanor.git";
    for (origin, expected) in [
        (
            "git@github.com:bob/my-nixos.git",
            "https://github.com/bob/my-nixos.git",
        ),
        (
            "https://git.example.org/bob/nixos.git",
            "https://git.example.org/bob/nixos.git",
        ),
        (upstream, upstream),
    ] {
        let fork = kept_flake(origin);

        let url = fs::read_to_string(fork.root.join("tooling/installer/_repository.nix")).unwrap();

        assert_eq!(url, format!("\"{expected}\"\n"), "{origin}");
    }
}

#[test]
fn a_github_fork_becomes_the_flake_of_the_kept_examples() {
    let fork = kept_flake("git@github.com:bob/my-nixos.git");

    assert_lines(
        &fork,
        SERVER,
        &[
            r"    feanor\.features\.auto-upgrade # .*",
            r#"  update\.flake = "github:bob/my-nixos";"#,
        ],
    );
    assert_lines(
        &fork,
        "hosts/example-pi/default.nix",
        &[r#"  # update\.flake = "github:bob/my-nixos";"#],
    );
}

#[test]
fn another_https_feanor_is_a_git_flake() {
    let fork = kept_flake("https://git.example.org/bob/nixos.git");

    assert_lines(
        &fork,
        SERVER,
        &[
            r"    feanor\.features\.auto-upgrade # .*",
            r#"  update\.flake = "git\+https://git\.example\.org/bob/nixos\.git";"#,
        ],
    );
}

#[test]
fn a_clone_of_upstream_comments_out_the_flake_and_auto_upgrade() {
    let fork = kept_flake("https://github.com/axelhamil/feanor.git");

    assert_lines(
        &fork,
        SERVER,
        &[
            r"    # feanor\.features\.auto-upgrade # .*",
            r#"  # update\.flake = "github:bob/nixos";"#,
        ],
    );
}

#[test]
fn the_repo_of_a_github_fork_is_named_in_the_secret_command() {
    let fork = Fork::with_origin("https://github.com/bob/my-nixos");
    let printed = fork.initialised(&[
        "--yes",
        "--host",
        "box",
        "--login",
        "bob",
        "--full-name",
        "Bob",
        "--email",
        "",
    ]);

    assert!(
        printed.lines().any(|line| line
            .starts_with("  gh secret set DEPLOY_SIGNING_KEY --env deploy --repo bob/my-nixos < ")),
        "{printed}"
    );
}

#[test]
fn a_checkout_whose_path_is_not_utf8_is_initialised() {
    let fork = Fork::named(OsStr::from_bytes(b"fork-\xff"));

    fork.initialised(&DESKTOP);

    assert!(fork.exists("hosts/my-box/default.nix"));
    assert!(
        fork.status()
            .contains(&"A  hosts/my-box/default.nix".to_owned())
    );
}

#[test]
fn a_failure_after_the_key_exists_keeps_it_and_says_where_once() {
    let fork = Fork::new();
    fs::write(fork.root.join(".git/index.lock"), "").unwrap();

    let output = fork.init(&DESKTOP);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    let kept: Vec<&str> = stderr
        .lines()
        .filter(|line| line.starts_with("feanor init: the deploy signing key is kept in "))
        .collect();
    assert_eq!(kept.len(), 1, "{stderr}");
    let file = kept[0]
        .trim_start_matches("feanor init: the deploy signing key is kept in ")
        .split(", its public key")
        .next()
        .unwrap();
    assert!(Path::new(file).is_file(), "{file}");
    assert!(Path::new(file).starts_with(&fork.runtime));
}

#[test]
fn interactive_answers_are_asked_in_order_and_a_wrong_one_is_asked_again() {
    let fork = Fork::new();
    let typed = [
        "-bad", "box", "", "", "bob", "Bob", "", "UTC", "", "", "n", "y",
    ];

    let mut child = fork
        .command(Path::new(env!("CARGO_BIN_EXE_feanor")))
        .arg("init")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write as _;
        let mut stdin = child.stdin.take().unwrap();
        stdin
            .write_all((typed.join("\n") + "\n").as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(
        stderr.contains("  a host name has 1 to 63 letters"),
        "{stderr}"
    );
    assert_lines(
        &fork,
        "hosts/box/default.nix",
        &[
            r"    feanor\.profiles\.desktop # .*",
            r#"  time\.timeZone = "UTC";.*"#,
            r#"  console\.keyMap = "us";.*"#,
        ],
    );
    assert_lines(
        &fork,
        "users/bob/default.nix",
        &[r#"      # email = "bob@example\.org";.*"#],
    );
    assert!(fork.exists("hosts/example-pi"));
    assert!(!fork.exists("hosts/example-server"));
}

#[test]
fn input_that_ends_before_an_answer_names_the_flag_to_pass() {
    let fork = Fork::new();

    let output = fork.init(&["--host", "box"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "feanor init: no answer for Example to copy (example example-server example-pi): pass --example, or --yes for the defaults\n"
    );
    assert_eq!(fork.status(), Vec::<String>::new());
}
