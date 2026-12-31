mod accounts;
mod clock;
mod commands;
mod executable;
mod files;
mod mounts;
mod sizes;
mod storage;
mod streams;

pub use executable::{find_in_path, is_executable};
pub use mounts::TempMounts;
pub use storage::remove_if_exists;

use crate::interrupt::Flag;
use crate::process::Stopping;

#[derive(Debug, Clone)]
pub struct Machine {
    stopping: Stopping,
}

impl Machine {
    #[must_use]
    pub fn new(stop: Option<Flag>) -> Self {
        Self {
            stopping: Stopping::on(stop),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_die(stop: Option<Flag>, die: fn(i32)) -> Self {
        Self {
            stopping: Stopping::with_die(stop, die),
        }
    }
}
