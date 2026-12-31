use std::io;
use std::path::{Path, PathBuf};

use feanor_contracts::machine::NewMachine;
use feanor_kit::interrupt::Flag;
use feanor_kit::{Commands, Files, InteractError, Invocation, Storage};

use crate::domain::event::{Key, NameRefusal};
use crate::domain::order::Disk;
use crate::domain::view::View;
use crate::error::BoundFailure;

pub trait Screens {
    fn draw(&mut self, view: &View) -> io::Result<()>;
    fn key(&mut self) -> Result<Key, InteractError>;
}

pub trait LiveCommands {
    fn follow(
        &self,
        invocation: &Invocation,
        log: &Path,
        on_line: &mut dyn FnMut(&str),
    ) -> io::Result<bool>;
}

pub trait MachineWriter {
    fn is_example(&self, host: &str) -> bool;
    fn refusal(
        &self,
        root: &Path,
        machine: &NewMachine,
    ) -> Result<Option<NameRefusal>, BoundFailure>;
    fn write(&self, root: &Path, machine: &NewMachine) -> Result<(), BoundFailure>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetLayout {
    pub system: String,
    pub disko: String,
    pub beside_windows: String,
    pub luks_name: String,
    pub passphrase_file: PathBuf,
    pub target_link: PathBuf,
}

pub trait TargetInstaller {
    fn disks(&self) -> Result<Vec<Disk>, BoundFailure>;
    fn resolve(&self, disk: &str) -> Result<String, BoundFailure>;
    fn hash(&self, password: &str) -> Result<String, BoundFailure>;
    fn hand_over(
        &self,
        layout: &TargetLayout,
        disk: &str,
        passphrase: &str,
    ) -> Result<(), BoundFailure>;
    fn layout_command(&self, layout: &TargetLayout, disk: &str, beside_windows: bool)
    -> Invocation;
    fn store_passwords(&self, hashes: &[(String, String)]) -> Result<(), BoundFailure>;
    fn hardware_command(&self) -> Invocation;
    fn install_command(&self, system: &str) -> Invocation;
    fn release(&self, layout: &TargetLayout);
}

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub files: &'a dyn Files,
    pub storage: &'a dyn Storage,
    pub live: &'a dyn LiveCommands,
    pub writer: &'a dyn MachineWriter,
    pub installer: &'a dyn TargetInstaller,
    pub interrupt: &'a Flag,
}
