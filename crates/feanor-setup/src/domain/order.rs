use feanor_contracts::machine::NewMachine;
use serde::Deserialize;

use crate::domain::field::Secret;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CarriedHost {
    pub name: String,
    pub users: Vec<String>,
    pub locale: String,
    pub keymap: String,
    pub dual_boot: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    pub name: String,
    pub description: String,
    pub partitions: Vec<String>,
}

const WINDOWS_FILE_SYSTEMS: [&str; 2] = ["ntfs", "BitLocker"];

impl Disk {
    pub(crate) fn short_name(&self) -> &str {
        self.name.strip_prefix("/dev/").unwrap_or(&self.name)
    }

    pub(crate) fn holds_windows(&self) -> bool {
        self.partitions
            .iter()
            .flat_map(|partition| partition.split_whitespace())
            .any(|word| WINDOWS_FILE_SYSTEMS.contains(&word))
    }
}

pub(crate) enum Machine {
    New(NewMachine),
    Carried { host: String, user: String },
}

impl Machine {
    pub(crate) fn host(&self) -> &str {
        match self {
            Self::New(machine) => &machine.host,
            Self::Carried { host, .. } => host,
        }
    }

    pub(crate) fn user(&self) -> &str {
        match self {
            Self::New(machine) => &machine.login,
            Self::Carried { user, .. } => user,
        }
    }

    pub(crate) fn author(&self) -> &str {
        match self {
            Self::New(machine) => &machine.full_name,
            Self::Carried { user, .. } => user,
        }
    }
}

pub(crate) enum Layout {
    Ready,
    Create {
        beside_windows: bool,
        passphrase: Secret,
    },
}

pub(crate) struct Order {
    pub machine: Machine,
    pub disk: String,
    pub layout: Layout,
    pub passwords: Vec<(String, Secret)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReadyDisk {
    pub disk: String,
    pub beside_windows: bool,
    pub users: Vec<String>,
}

impl ReadyDisk {
    pub(crate) fn has_password_of(&self, user: &str) -> bool {
        self.users.iter().any(|known| known == user)
    }
}
