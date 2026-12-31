use std::path::Path;
use std::time::Duration;

use feanor_kit::{Invocation, ProviderFailure};

use crate::app::ports::Ports;
use crate::domain::wifi::{self, Network, PROFILE_ID};
use crate::error::Error;

const PROFILES: &str = "/etc/NetworkManager/system-connections";
const PROFILE: &str = "/etc/NetworkManager/system-connections/feanor-setup.nmconnection";
const KEPT_PROFILES: &str = "/mnt/persist/etc/NetworkManager/system-connections";
const KEPT_PROFILE: &str =
    "/mnt/persist/etc/NetworkManager/system-connections/feanor-setup.nmconnection";
const JOIN_TIMEOUT: Duration = Duration::from_secs(90);

pub(crate) fn is_online(ports: &Ports, url: &str) -> bool {
    succeeds(
        ports,
        &Invocation::new(
            "curl",
            &["--silent", "--fail", "--head", "--max-time", "10", url],
        ),
    )
}

pub(crate) fn find(ports: &Ports) -> Vec<Network> {
    let list = Invocation::new(
        "nmcli",
        &[
            "--terse",
            "--fields",
            "SSID,SIGNAL,SECURITY",
            "device",
            "wifi",
            "list",
            "--rescan",
            "yes",
        ],
    );
    let answer = ports.commands.run(&list).unwrap_or_default();
    wifi::networks(&answer.stdout)
}

pub(crate) fn join(ports: &Ports, network: &Network, password: &str) -> Result<bool, Error> {
    let profile = wifi::profile(network, password);
    write_profile(ports, PROFILES, PROFILE, profile.as_bytes())?;

    let joined = succeeds(
        ports,
        &Invocation::new("nmcli", &["connection", "load", PROFILE]),
    ) && succeeds(
        ports,
        &Invocation::new("nmcli", &["connection", "up", "uuid", PROFILE_ID]).timeout(JOIN_TIMEOUT),
    );
    if !joined {
        ports.storage.remove(Path::new(PROFILE));
    }
    Ok(joined)
}

pub(crate) fn keep_profile(ports: &Ports) -> Result<(), Error> {
    let Ok(profile) = ports.files.read(Path::new(PROFILE)) else {
        return Ok(());
    };
    write_profile(ports, KEPT_PROFILES, KEPT_PROFILE, &profile)
}

fn write_profile(ports: &Ports, folder: &str, file: &str, profile: &[u8]) -> Result<(), Error> {
    ports
        .storage
        .install_dir(Path::new(folder), 0o700)
        .map_err(ProviderFailure::of("create", Path::new(folder)))?;
    ports
        .storage
        .install_file(Path::new(file), profile, 0o600)
        .map_err(ProviderFailure::of("write", Path::new(file)))?;
    Ok(())
}

fn succeeds(ports: &Ports, invocation: &Invocation) -> bool {
    ports
        .commands
        .run(invocation)
        .is_ok_and(|answer| answer.succeeded())
}
