mod error;
mod infra;
mod qemu;

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

use feanor_kit::interrupt::{Flag, Interrupted};
use feanor_kit::{Answer, Commands, Exit, Files, Invocation, Machine, RunError};

pub use error::Error;
use infra::{Runtime, State};

use crate::jobs::EVALUATION_OUTPUT_LIMIT;

const GUIDED: &str = "guided-installer";
const DEVICES: &str = "/dev/";
const BUILD_TIMEOUT: Duration = Duration::from_hours(24);
const SOCKET_ATTEMPTS: u32 = 100;
const SOCKET_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskSize(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("--disk-size takes a size, such as 32G")]
pub struct DiskSizeInvalid;

impl FromStr for DiskSize {
    type Err = DiskSizeInvalid;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let digits = text.strip_suffix(['K', 'M', 'G', 'T']).unwrap_or(text);
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(DiskSizeInvalid);
        }
        Ok(Self(text.to_owned()))
    }
}

pub struct Request {
    pub host: Option<String>,
    pub disk_size: DiskSize,
    pub reset: bool,
}

impl Request {
    fn name(&self) -> &str {
        self.host.as_deref().unwrap_or(GUIDED)
    }

    fn installable(&self) -> String {
        match &self.host {
            Some(host) => format!(".#installer-{host}"),
            None => ".#installer".to_owned(),
        }
    }
}

pub struct Environment {
    pub installer_hosts: String,
    pub kvm: PathBuf,
    pub firmware: PathBuf,
    pub firmware_variables: PathBuf,
    pub state_home: Option<PathBuf>,
    pub runtime_dir: PathBuf,
}

pub struct Ports<'a> {
    pub builder: &'a Machine,
    pub runner: &'a Machine,
    pub interrupt: &'a Flag,
}

enum Stop {
    Said(Exit),
    Failed(Error),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

impl From<Interrupted> for Stop {
    fn from(Interrupted(signal): Interrupted) -> Self {
        Self::Said(Exit::Signal(signal))
    }
}

pub fn refuse_devices(words: &[OsString]) -> Result<(), Error> {
    let device = words
        .iter()
        .map(|word| word.to_string_lossy())
        .find(|word| {
            let value = word.split_once('=').map_or("", |(_, value)| value);
            word.starts_with(DEVICES) || value.starts_with(DEVICES)
        });
    match device {
        Some(device) => Err(Error::Device(device.into_owned())),
        None => Ok(()),
    }
}

pub fn run(
    request: &Request,
    environment: &Environment,
    ports: &Ports,
    out: &mut dyn Write,
) -> Result<Exit, Error> {
    match install(request, environment, ports, out) {
        Ok(()) => Ok(Exit::Success),
        Err(Stop::Said(exit)) => Ok(exit),
        Err(Stop::Failed(error)) => Err(error),
    }
}

fn install(
    request: &Request,
    environment: &Environment,
    ports: &Ports,
    out: &mut dyn Write,
) -> Result<(), Stop> {
    let name = request.name();
    if let Some(host) = &request.host {
        check_host(host, &environment.installer_hosts)?;
    }
    if !infra::is_writable(&environment.kvm) {
        return Err(Error::Kvm(environment.kvm.clone()).into());
    }
    let state_home = environment.state_home.as_deref().ok_or(Error::NoHome)?;

    let iso = ports.iso(&request.installable())?;
    ports.interrupt.checkpoint()?;

    let state = State::prepare(
        state_home,
        name,
        request.reset,
        &environment.firmware_variables,
    )
    .map_err(Error::Files)?;
    ports.create_disk(&state.disk(), &request.disk_size)?;

    let runtime = Runtime::create(&environment.runtime_dir).map_err(Error::Files)?;
    ports.start_tpm(&state, &runtime)?;

    let _ = writeln!(
        out,
        "try-install: {name}, state in {}",
        state.dir().display()
    );
    let vm = qemu::vm(name, &environment.firmware, &state, &runtime.socket(), &iso);
    let ran = ports.runner.attach_until_stopped(&vm, ports.interrupt);
    ports.finished(ran)
}

fn check_host(host: &str, installer_hosts: &str) -> Result<(), Error> {
    let known: Vec<&str> = installer_hosts.split_whitespace().collect();
    if known.contains(&host) {
        return Ok(());
    }
    Err(Error::Host {
        host: host.to_owned(),
        known: known.join(", "),
    })
}

impl Ports<'_> {
    fn iso(&self, installable: &str) -> Result<PathBuf, Stop> {
        let nix_build = Invocation::new(
            "nix",
            &["build", "--no-link", "--print-out-paths", installable],
        )
        .timeout(BUILD_TIMEOUT)
        .output_limit(EVALUATION_OUTPUT_LIMIT)
        .loud();
        let built = self.builder.run(&nix_build).unwrap_or_default();
        if !built.succeeded() {
            return Err(Stop::Said(Exit::Child(built.exit_code())));
        }

        let dir = Path::new(built.line()).join("iso");
        let mut names = self.builder.list(&dir);
        names.sort();
        let iso = names
            .iter()
            .map(|name| dir.join(name))
            .find(|path| path.extension().is_some_and(|extension| extension == "iso"));
        Ok(iso.ok_or(Error::NoIso(dir))?)
    }

    fn create_disk(&self, disk: &Path, size: &DiskSize) -> Result<(), Stop> {
        if infra::exists(disk) {
            return Ok(());
        }
        let path = disk.display().to_string();
        self.attach(Invocation::new(
            "qemu-img",
            &["create", "-q", "-f", "qcow2", &path, &size.0],
        ))
    }

    fn start_tpm(&self, state: &State, runtime: &Runtime) -> Result<(), Stop> {
        let socket = runtime.socket();
        self.attach(qemu::tpm(&state.tpm(), &socket, &runtime.pid_file()))?;

        for _ in 0..SOCKET_ATTEMPTS {
            self.interrupt.checkpoint()?;
            if infra::is_socket(&socket) {
                return Ok(());
            }
            std::thread::sleep(SOCKET_INTERVAL);
        }
        Err(Error::NoSocket.into())
    }

    fn attach(&self, invocation: Invocation) -> Result<(), Stop> {
        self.finished(self.runner.run(&invocation.attached()))
    }

    fn finished(&self, ran: Result<Answer, RunError>) -> Result<(), Stop> {
        self.interrupt.checkpoint()?;
        let answer = ran.map_err(Error::Run)?;
        if !answer.succeeded() {
            return Err(Stop::Said(Exit::Child(answer.exit_code())));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_size_is_digits_and_at_most_one_unit() {
        for size in ["8", "32G", "500M", "1T", "64K"] {
            assert!(size.parse::<DiskSize>().is_ok(), "{size}");
        }
        for size in ["", "G", "lots", "32GB", "-8G", "3.5G", "8g", " 8G"] {
            assert!(size.parse::<DiskSize>().is_err(), "{size:?}");
        }
    }

    #[test]
    fn a_device_is_found_as_a_word_or_as_the_value_of_an_option() {
        for words in [
            &["/dev/nvme0n1"][..],
            &["--help", "/dev/sda"],
            &["example", "--disk-size", "/dev/sdb"],
            &["example", "--disk-size=/dev/sdb"],
            &["example", "--", "/dev/sda"],
        ] {
            let words: Vec<OsString> = words.iter().map(OsString::from).collect();
            assert!(refuse_devices(&words).is_err(), "{words:?}");
        }
        assert!(refuse_devices(&["example".into(), "--reset".into()]).is_ok());
    }
}
