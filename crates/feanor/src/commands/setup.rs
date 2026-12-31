#![expect(clippy::disallowed_methods)]

use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use feanor_contracts::machine::NewMachine;
use feanor_init::{self as init, AnswerRejected};
use feanor_install as install;
use feanor_kit::interrupt::Flag;
use feanor_kit::process::privilege;
use feanor_kit::{Console, Exit, Invocation, Machine, load_settings};
use feanor_setup::{
    self as setup, BoundFailure, Disk, Error, FullScreen, LiveProcesses, MachineWriter,
    NameRefusal, Ports, SetupConfig, TargetInstaller, TargetLayout,
};

use super::{finish, program};

pub(crate) fn setup_command(args: &[OsString]) -> ExitCode {
    finish("feanor setup", run(args))
}

fn run(args: &[OsString]) -> Result<Exit, Error> {
    if !args.is_empty() {
        return Err(Error::Arguments);
    }
    let machine = Machine::new(None);
    let path = env::var_os(setup::CONFIG_VARIABLE).map(PathBuf::from);
    let config: SetupConfig = load_settings(&machine, path.as_deref())?;
    if !privilege::runs_as_root() {
        return Err(Error::Sudo(privilege::exec_as_root(
            &program(),
            &["setup".into()],
        )));
    }

    let interrupt = Flag::register().map_err(Error::Signals)?;
    let ports = Ports {
        commands: &machine,
        files: &machine,
        storage: &machine,
        live: &LiveProcesses,
        writer: &HostWriter { machine: &machine },
        installer: &DiskInstaller {
            machine: &machine,
            interrupt: &interrupt,
        },
        interrupt: &interrupt,
    };
    let mut screens = FullScreen::open(interrupt.clone()).map_err(Error::Terminal)?;
    setup::setup(&config, &ports, &mut screens)
}

struct HostWriter<'m> {
    machine: &'m Machine,
}

impl MachineWriter for HostWriter<'_> {
    fn is_example(&self, host: &str) -> bool {
        init::is_shipped_example(host)
    }

    fn refusal(
        &self,
        root: &Path,
        machine: &NewMachine,
    ) -> Result<Option<NameRefusal>, BoundFailure> {
        let refused = init::refuse_names(self.machine, root, machine).map_err(bound)?;
        Ok(refused.map(|refusal| match refusal {
            AnswerRejected::HostTaken(_) => NameRefusal::HostTaken,
            AnswerRejected::HostName => NameRefusal::Host,
            AnswerRejected::Login => NameRefusal::Login,
            _ => NameRefusal::FullName,
        }))
    }

    fn write(&self, root: &Path, machine: &NewMachine) -> Result<(), BoundFailure> {
        init::write_machine(self.machine, self.machine, root, machine).map_err(bound)
    }
}

struct DiskInstaller<'m> {
    machine: &'m Machine,
    interrupt: &'m Flag,
}

impl DiskInstaller<'_> {
    fn with_ports<T>(&self, work: impl FnOnce(&mut install::Ports) -> T) -> T {
        let quiet = Some(self.interrupt.clone());
        work(&mut install::Ports {
            commands: self.machine,
            files: self.machine,
            storage: self.machine,
            terminal: &mut Console::new(io::stdin(), io::sink(), quiet),
        })
    }
}

impl TargetInstaller for DiskInstaller<'_> {
    fn disks(&self) -> Result<Vec<Disk>, BoundFailure> {
        let disks = self.with_ports(|ports| install::list_disks(ports));
        let disks = disks.map_err(bound)?.into_iter();
        Ok(disks
            .map(|disk| Disk {
                name: disk.name,
                description: disk.description,
                partitions: disk.partitions,
            })
            .collect())
    }

    fn resolve(&self, disk: &str) -> Result<String, BoundFailure> {
        self.with_ports(|ports| install::resolve_disk(ports, disk))
            .map_err(bound)
    }

    fn hash(&self, password: &str) -> Result<String, BoundFailure> {
        self.with_ports(|ports| install::hash_password(ports, password.as_bytes()))
            .map_err(bound)
    }

    fn hand_over(
        &self,
        layout: &TargetLayout,
        disk: &str,
        passphrase: &str,
    ) -> Result<(), BoundFailure> {
        let config = config_of(layout);
        self.with_ports(|ports| {
            install::hand_over(&config, ports, disk, passphrase.as_bytes()).map_err(bound)
        })
    }

    fn layout_command(
        &self,
        layout: &TargetLayout,
        disk: &str,
        beside_windows: bool,
    ) -> Invocation {
        install::layout_command(&config_of(layout), disk, beside_windows)
    }

    fn store_passwords(&self, hashes: &[(String, String)]) -> Result<(), BoundFailure> {
        self.with_ports(|ports| install::store_passwords(ports, hashes))
            .map_err(bound)
    }

    fn hardware_command(&self) -> Invocation {
        install::hardware_command()
    }

    fn install_command(&self, system: &str) -> Invocation {
        install::install_command(system)
    }

    fn release(&self, layout: &TargetLayout) {
        self.with_ports(|ports| install::release(&config_of(layout), ports));
    }
}

fn config_of(layout: &TargetLayout) -> install::Config {
    install::Config {
        host_name: String::new(),
        system: layout.system.clone(),
        disko: layout.disko.clone(),
        beside_windows: layout.beside_windows.clone(),
        dual_boot: true,
        target_link: layout.target_link.clone(),
        passphrase_file: layout.passphrase_file.clone(),
        luks_name: layout.luks_name.clone(),
        users: Vec::new(),
    }
}

fn bound(error: impl feanor_kit::Coded + 'static) -> BoundFailure {
    Box::new(error)
}
