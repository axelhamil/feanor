use std::path::Path;

use crate::app::ports::Ports;
use crate::domain::choices::Processor;
use crate::domain::region::REGIONS;
use crate::domain::wizard::Facts;
use crate::error::Error;
use crate::settings::SetupConfig;

const PCI_DEVICES: &str = "/sys/bus/pci/devices";
const NVIDIA_VENDOR: &str = "0x10de";
const DISPLAY_CLASS: &str = "0x03";
const KIB_PER_MIB: u64 = 1024;

pub(crate) fn read(config: &SetupConfig, ports: &Ports) -> Facts {
    let hosts = config.hosts.iter();
    Facts {
        version: config.version.clone(),
        hosts: hosts
            .filter(|host| !ports.writer.is_example(&host.name))
            .cloned()
            .collect(),
        zones: time_zones(ports),
        has_nvidia: has_nvidia(ports),
        processor: processor(ports),
    }
}

pub(crate) fn refuse_low_memory(ports: &Ports, needed: u64) -> Result<(), Error> {
    let found = text(ports, Path::new("/proc/meminfo"))
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))
        .and_then(|total| total.split_whitespace().next()?.parse::<u64>().ok())
        .map(|kib| kib / KIB_PER_MIB);
    match found {
        Some(found) if found < needed => Err(Error::Memory { found, needed }),
        _ => Ok(()),
    }
}

fn time_zones(ports: &Ports) -> Vec<String> {
    let table = text(ports, Path::new("/etc/zoneinfo/zone.tab"));
    let mut zones: Vec<String> = table
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split('\t').nth(2))
        .chain(REGIONS.iter().map(|region| region.time_zone))
        .chain(["UTC"])
        .map(str::to_owned)
        .collect();
    zones.sort();
    zones.dedup();
    zones
}

fn processor(ports: &Ports) -> Option<Processor> {
    let described = text(ports, Path::new("/proc/cpuinfo"));
    let vendor = described
        .lines()
        .find_map(|line| line.strip_prefix("vendor_id")?.split(':').nth(1))?;
    match vendor.trim() {
        "GenuineIntel" => Some(Processor::Intel),
        "AuthenticAMD" => Some(Processor::Amd),
        _ => None,
    }
}

fn has_nvidia(ports: &Ports) -> bool {
    let devices = Path::new(PCI_DEVICES);
    ports.files.list(devices).iter().any(|device| {
        let attribute = |name| text(ports, &devices.join(device).join(name));
        attribute("vendor").trim() == NVIDIA_VENDOR && attribute("class").starts_with(DISPLAY_CLASS)
    })
}

fn text(ports: &Ports, path: &Path) -> String {
    let bytes = ports.files.read(path).unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}
