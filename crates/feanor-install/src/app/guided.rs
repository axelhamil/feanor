use feanor_kit::{Invocation, ProviderFailure};

use crate::app::install::{Release, check_disk};
use crate::app::ports::Ports;
use crate::app::{disks, install, secrets};
use crate::error::Error;
use crate::settings::Config;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    pub name: String,
    pub description: String,
    pub partitions: Vec<String>,
}

pub fn list_disks(ports: &Ports) -> Result<Vec<Disk>, Error> {
    let mut found = Vec::new();
    for name in disks::list(ports)? {
        found.push(Disk {
            description: disks::describe(ports, &name)?,
            partitions: disks::held_by(ports, &name)?,
            name,
        });
    }
    Ok(found)
}

pub fn resolve_disk(ports: &Ports, disk: &str) -> Result<String, Error> {
    check_disk(ports, disk)
}

pub fn hash_password(ports: &mut Ports, password: &[u8]) -> Result<String, Error> {
    secrets::hash(ports, password)
}

pub fn hand_over(
    config: &Config,
    ports: &Ports,
    target: &str,
    passphrase: &[u8],
) -> Result<(), ProviderFailure> {
    install::hand_over(config, ports, target, passphrase)
}

pub fn store_passwords(ports: &Ports, hashes: &[(String, String)]) -> Result<(), ProviderFailure> {
    secrets::write(ports, hashes)
}

#[must_use]
pub fn layout_command(config: &Config, target: &str, beside_windows: bool) -> Invocation {
    install::layout(config, target, beside_windows)
}

#[must_use]
pub fn hardware_command() -> Invocation {
    install::hardware_report()
}

#[must_use]
pub fn install_command(system: &str) -> Invocation {
    install::nixos_install(system)
}

pub fn release(config: &Config, ports: &Ports) {
    drop(Release {
        commands: ports.commands,
        storage: ports.storage,
        config,
    });
}
