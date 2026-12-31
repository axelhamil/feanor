use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};

use feanor_contracts::machine::NewMachine;
use feanor_kit::interrupt::{Flag, Interrupted, SIGINT};
use feanor_kit::{Answer, Commands, Exit, InteractError, Invocation};
use feanor_testkit::{Expect, FakeMachine};

use crate::app::ports::{
    LiveCommands, MachineWriter, Ports, Screens, TargetInstaller, TargetLayout,
};
use crate::app::setup::setup;
use crate::domain::event::{Key, NameRefusal};
use crate::domain::order::{CarriedHost, Disk};
use crate::domain::view::{Block, View};
use crate::error::{BoundFailure, Error};
use crate::settings::SetupConfig;

pub(crate) const ERASE: &str = "erase /dev/vda";
pub(crate) const BESIDE: &str = "beside-windows /dev/vda";
pub(crate) const EVALUATION: &str = "nix --extra-experimental-features nix-command flakes eval";
pub(crate) const DOWNLOAD: &str = "nix-store --realise --store /mnt";

pub(crate) fn evaluated(checkout: &str, wipes_home: bool) -> Answer {
    Answer::ok(&format!(
        r#"{{"system":"/nix/store/system","systemDerivation":"/nix/store/system.drv",
        "disko":"/nix/store/disko/bin/disko","diskoDerivation":"/nix/store/disko.drv",
        "besideWindows":"/nix/store/beside/bin/beside","besideWindowsDerivation":"/nix/store/beside.drv",
        "luksName":"cryptroot","passphraseFile":"/tmp/secret.key",
        "checkout":"{checkout}","wipesHome":{wipes_home}}}"#
    ))
}

pub(crate) fn machine() -> FakeMachine {
    FakeMachine::new()
        .otherwise(Answer::ok(""))
        .answer(
            Expect::starts_with(EVALUATION),
            evaluated("/home/bob/feanor", false),
        )
        .file("/proc/meminfo", "MemTotal:       8000000 kB\n")
        .file(
            "/etc/zoneinfo/zone.tab",
            "#code\nFR\t+4852+00220\tEurope/Paris\nCH\t+4723+00832\tEurope/Zurich\n",
        )
        .file("/mnt/etc/passwd", "bob:x:1000:100::/home/bob:/bin/sh\n")
}

pub(crate) struct Guided {
    pub machine: FakeMachine,
    pub hosts: Vec<CarriedHost>,
    pub partitions: Vec<String>,
    pub taken: Option<NameRefusal>,
    pub written: RefCell<Vec<NewMachine>>,
    pub seen: RefCell<Vec<View>>,
}

impl Guided {
    pub(crate) fn on(machine: FakeMachine) -> Self {
        Self {
            machine,
            hosts: Vec::new(),
            partitions: Vec::new(),
            taken: None,
            written: RefCell::default(),
            seen: RefCell::default(),
        }
    }

    pub(crate) fn run(&self, keys: &str) -> Result<Exit, Error> {
        let config = SetupConfig {
            source: PathBuf::from("/nix/store/source"),
            upstream: "https://example.org/feanor.git".to_owned(),
            version: "1.2.3".to_owned(),
            online_check: "https://cache.example.org".to_owned(),
            minimum_memory: 4000,
            minimum_memory_beside_windows: 7000,
            hosts: self.hosts.clone(),
        };
        let ports = Ports {
            commands: &self.machine,
            files: &self.machine,
            storage: &self.machine,
            live: self,
            writer: self,
            installer: self,
            interrupt: &Flag::default(),
        };
        let mut screens = Pressed {
            keys: keys.chars().map(key).collect(),
            seen: &self.seen,
        };
        setup(&config, &ports, &mut screens)
    }

    pub(crate) fn titles(&self) -> Vec<String> {
        let mut titles: Vec<String> = self
            .seen
            .borrow()
            .iter()
            .map(|view| view.title.clone())
            .collect();
        titles.dedup();
        titles
    }

    pub(crate) fn last(&self) -> View {
        self.seen.borrow().last().unwrap().clone()
    }

    pub(crate) fn values(&self) -> Vec<String> {
        let blocks = self.last().blocks.into_iter();
        blocks
            .filter_map(|block| match block {
                Block::Field { value, .. } => Some(value),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn place_of(&self, prefix: &str) -> usize {
        let ran = self.machine.ran();
        let place = ran.iter().position(|line| line.starts_with(prefix));
        place.unwrap_or_else(|| panic!("{prefix} did not run: {ran:#?}"))
    }

    fn note(&self, line: &str) {
        let words: Vec<&str> = line.split(' ').collect();
        self.machine
            .run(&Invocation::new(words[0], &words[1..]))
            .unwrap();
    }
}

fn key(symbol: char) -> Key {
    match symbol {
        '\n' => Key::Enter,
        '\t' => Key::Next,
        '↓' => Key::Down,
        '↑' => Key::Up,
        '←' => Key::Back,
        '⌫' => Key::Erase,
        typed => Key::Typed(typed),
    }
}

struct Pressed<'a> {
    keys: VecDeque<Key>,
    seen: &'a RefCell<Vec<View>>,
}

impl Screens for Pressed<'_> {
    fn draw(&mut self, view: &View) -> io::Result<()> {
        self.seen.borrow_mut().push(view.clone());
        Ok(())
    }

    fn key(&mut self) -> Result<Key, InteractError> {
        self.keys
            .pop_front()
            .ok_or_else(|| Interrupted(SIGINT).into())
    }
}

impl LiveCommands for Guided {
    fn follow(
        &self,
        invocation: &Invocation,
        _: &Path,
        on_line: &mut dyn FnMut(&str),
    ) -> io::Result<bool> {
        let answer = self.machine.run(invocation).unwrap();
        answer.output().lines().for_each(on_line);
        Ok(answer.succeeded())
    }
}

impl MachineWriter for Guided {
    fn is_example(&self, host: &str) -> bool {
        host == "example"
    }

    fn refusal(&self, _: &Path, _: &NewMachine) -> Result<Option<NameRefusal>, BoundFailure> {
        Ok(self.taken)
    }

    fn write(&self, _: &Path, machine: &NewMachine) -> Result<(), BoundFailure> {
        self.written.borrow_mut().push(machine.clone());
        Ok(())
    }
}

impl TargetInstaller for Guided {
    fn disks(&self) -> Result<Vec<Disk>, BoundFailure> {
        Ok(vec![Disk {
            name: "/dev/vda".to_owned(),
            description: "20G".to_owned(),
            partitions: self.partitions.clone(),
        }])
    }

    fn resolve(&self, disk: &str) -> Result<String, BoundFailure> {
        Ok(disk.to_owned())
    }

    fn hash(&self, _: &str) -> Result<String, BoundFailure> {
        Ok("$y$hash".to_owned())
    }

    fn hand_over(&self, _: &TargetLayout, disk: &str, _: &str) -> Result<(), BoundFailure> {
        self.note(&format!("hand-over {disk}"));
        Ok(())
    }

    fn layout_command(&self, _: &TargetLayout, disk: &str, beside_windows: bool) -> Invocation {
        let program = if beside_windows {
            "beside-windows"
        } else {
            "erase"
        };
        Invocation::new(program, &[disk])
    }

    fn store_passwords(&self, hashes: &[(String, String)]) -> Result<(), BoundFailure> {
        for (user, hash) in hashes {
            self.note(&format!("store-password {user} {hash}"));
        }
        Ok(())
    }

    fn hardware_command(&self) -> Invocation {
        Invocation::new("nixos-facter", &[])
    }

    fn install_command(&self, system: &str) -> Invocation {
        Invocation::new("nixos-install", &["--system", system])
    }

    fn release(&self, _: &TargetLayout) {
        self.note("release");
    }
}
