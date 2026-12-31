use feanor_contracts::machine::NewMachine;

use crate::domain::field::Secret;
use crate::domain::order::{Disk, Order, ReadyDisk};
use crate::domain::wifi::Network;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Next,
    Previous,
    Enter,
    Back,
    Erase,
    Quit,
    Typed(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameRefusal {
    FullName,
    Login,
    Host,
    HostTaken,
}

pub(crate) enum Event {
    Pressed(Key),
    KeyboardApplied(bool),
    NetworksFound { online: bool, found: Vec<Network> },
    Joined(bool),
    NamesChecked(Option<NameRefusal>),
    DisksFound(Vec<Disk>),
    Installed,
    Stopped(Stopped),
}

pub(crate) struct Stopped {
    pub reason: String,
    pub online: bool,
    pub ready: Option<ReadyDisk>,
}

pub(crate) enum Effect {
    ApplyKeyboard(String),
    FindNetworks,
    Join(Network, Secret),
    CheckNames(NewMachine),
    FindDisks,
    Install(Order),
    Restart,
    Quit,
}

impl Effect {
    pub(crate) fn takes_time(&self) -> bool {
        matches!(self, Self::FindNetworks | Self::Join(..) | Self::FindDisks)
    }
}
