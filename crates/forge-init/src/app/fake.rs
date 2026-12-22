use std::io;
use std::path::{Path, PathBuf};

use forge_kit::interrupt::Flag;
use forge_kit::{Answer, Invocation, Storage, report};
use forge_testkit::{Expect, FakeMachine, Typed};

use crate::app::ports::Ports;
use crate::app::run::Environment;
use crate::app::steps;
use crate::domain::options::{Parsed, parse};

pub const ROOT: &str = "/fork";

pub const HOST: &str = include_str!("../../tests/fixtures/init/modules/hosts/example/default.nix");
pub const SERVER: &str =
    include_str!("../../tests/fixtures/init/modules/hosts/example-server/default.nix");
pub const PI: &str = include_str!("../../tests/fixtures/init/modules/hosts/example-pi/default.nix");
pub const PERSON: &str = include_str!("../../tests/fixtures/init/modules/users/alice/default.nix");
pub const README: &str = include_str!("../../tests/fixtures/init/README.md");

pub const PUBLIC_KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFake deploy\n";

pub fn fork() -> FakeMachine {
    [
        ("modules/hosts/example/default.nix", HOST),
        ("modules/hosts/example-server/default.nix", SERVER),
        ("modules/hosts/example-pi/default.nix", PI),
        ("modules/users/alice/default.nix", PERSON),
        ("README.md", README),
    ]
    .into_iter()
    .fold(FakeMachine::new(), |machine, (path, text)| {
        machine.file(Path::new(ROOT).join(path), text)
    })
    .dir("/run/user/1000")
    .symlink(
        "/etc/localtime",
        "/nix/store/tzdata/share/zoneinfo/Europe/Berlin",
    )
    .otherwise(Answer::ok(""))
    .answer(
        "git rev-parse --is-inside-work-tree --show-cdup",
        Answer::ok("true\n\n"),
    )
    .answer("git -C . remote get-url origin", Answer::exited(2))
    .on(Expect::starts_with("ssh-keygen "), write_key_pair)
}

fn write_key_pair(machine: &FakeMachine, invocation: &Invocation) {
    let Some(file) = invocation.args.last() else {
        return;
    };
    for (path, text) in [
        (file.clone(), "PRIVATE"),
        (format!("{file}.pub"), PUBLIC_KEY),
    ] {
        let written = machine.write(Path::new(&path), text.as_bytes());
        assert!(written.is_ok(), "{path}: {written:?}");
    }
}

pub trait ForkFiles {
    fn text(&self, relative: &str) -> Option<String>;
}

impl ForkFiles for FakeMachine {
    fn text(&self, relative: &str) -> Option<String> {
        self.content(&Path::new(ROOT).join(relative))
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }
}

pub fn environment() -> Environment {
    Environment {
        upstream: "axelhamil/feanor".to_owned(),
        runtime_dir: Some(PathBuf::from("/run/user/1000")),
        temp_dir: PathBuf::from("/tmp"),
        language: "de_DE.utf8".to_owned(),
        nix_on_path: false,
        unique: "42-7".to_owned(),
    }
}

pub struct Outcome {
    pub code: u8,
    pub out: String,
    pub err: String,
    pub prompts: Vec<String>,
}

pub fn run_init(
    machine: &FakeMachine,
    terminal: &mut Typed,
    flag: &Flag,
    env: &Environment,
    args: &[&str],
) -> Outcome {
    let mut out = Vec::new();
    let outcome = run_init_into(machine, terminal, flag, env, args, &mut out);
    Outcome {
        out: String::from_utf8_lossy(&out).into_owned(),
        ..outcome
    }
}

pub fn run_init_into(
    machine: &FakeMachine,
    terminal: &mut Typed,
    flag: &Flag,
    env: &Environment,
    args: &[&str],
    out: &mut dyn io::Write,
) -> Outcome {
    let args: Vec<_> = args.iter().map(std::ffi::OsString::from).collect();
    let Ok(Parsed::Run(flags)) = parse(&args) else {
        panic!("the arguments were refused");
    };
    let mut err = Vec::new();
    let enter = |_: &Path| Ok(PathBuf::from(ROOT));
    let done = {
        let mut ports = Ports {
            commands: machine,
            files: machine,
            storage: machine,
            terminal,
            interrupt: flag,
            enter: &enter,
            out,
            err: &mut err,
        };
        steps::init(&flags, env, &mut ports)
    };
    let code = done
        .unwrap_or_else(|error| report("forge init", &error, &mut err))
        .code();
    Outcome {
        code,
        out: String::new(),
        err: String::from_utf8_lossy(&err).into_owned(),
        prompts: terminal.prompts.clone(),
    }
}
