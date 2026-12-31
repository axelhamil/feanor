use std::path::{Path, PathBuf};

use feanor_kit::{Invocation, ProviderFailure};
use serde::Deserialize;

use crate::app::live::Live;
use crate::app::ports::{Ports, TargetLayout};
use crate::app::repository::{self, Home};
use crate::app::{machine_facts, network};
use crate::domain::event::{Event, Stopped};
use crate::domain::order::{Layout, Machine, Order, ReadyDisk};
use crate::domain::progress::{Progress, Stage};
use crate::error::Error;
use crate::settings::{LOG, REPOSITORY, SetupConfig, TARGET_LINK, WORK};

const NIX_FEATURES: [&str; 2] = ["--extra-experimental-features", "nix-command flakes"];
const TARGET_STORE: &str = "/mnt";
const FROM_THE_LIVE_STORE: [&str; 2] = ["--extra-substituters", "auto?trusted=1"];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Evaluated {
    system: String,
    system_derivation: String,
    disko: String,
    disko_derivation: String,
    beside_windows: String,
    beside_windows_derivation: String,
    luks_name: String,
    passphrase_file: PathBuf,
    checkout: Option<String>,
    wipes_home: bool,
}

fn description() -> String {
    format!(
        "host: let
  inherit (host) config;
  chosen = host.extendModules {{ modules = [ {{ disk.device = \"{TARGET_LINK}\"; }} ]; }};
  program = package: \"${{package}}/bin/${{package.meta.mainProgram}}\";
  disko = chosen.config.system.build.destroyFormatMount;
  besideWindows = config.system.build.installBesideWindows;
in {{
  system = config.system.build.toplevel.outPath;
  systemDerivation = config.system.build.toplevel.drvPath;
  disko = program disko;
  diskoDerivation = disko.drvPath;
  besideWindows = program besideWindows;
  besideWindowsDerivation = besideWindows.drvPath;
  luksName = config.disko.devices.disk.main.content.partitions.luks.content.name;
  passphraseFile = config.disk.passphraseFile;
  checkout = config.update.flake;
  wipesHome = config.impermanence.wipeHome;
}}"
    )
}

pub(crate) fn install(
    config: &SetupConfig,
    ports: &Ports,
    order: Order,
    ready: Option<ReadyDisk>,
    show: &mut dyn FnMut(&Progress) -> Result<(), Error>,
) -> Result<Event, Error> {
    let live = Live {
        ports,
        progress: Progress::at(Stage::Check),
        show,
    };
    let mut run = Run {
        config,
        live,
        ready,
        layout: None,
    };
    let Err(error) = run.steps(order) else {
        return Ok(Event::Installed);
    };
    let ends_the_setup = matches!(error, Error::Interrupted(_) | Error::Terminal(_));
    if ends_the_setup || run.ready.is_none() {
        run.release();
    }
    if ends_the_setup {
        return Err(error);
    }
    Ok(Event::Stopped(Stopped {
        reason: error.to_string(),
        online: !matches!(error, Error::Offline(_)),
        ready: run.ready,
    }))
}

struct Run<'r, 'p> {
    config: &'r SetupConfig,
    live: Live<'r, 'p>,
    ready: Option<ReadyDisk>,
    layout: Option<TargetLayout>,
}

impl Run<'_, '_> {
    fn steps(&mut self, order: Order) -> Result<(), Error> {
        self.start(Stage::Check)?;
        let hashes = self.check(&order)?;

        self.start(Stage::Write)?;
        repository::write(self.config, &self.live, &order.machine)?;

        self.start(Stage::Evaluate)?;
        let evaluated = self.evaluate(order.machine.host())?;
        if self.ready.is_some() {
            self.layout = Some(layout_of(&evaluated));
        }
        self.build_here(&evaluated.disko_derivation)?;

        if let Layout::Create {
            beside_windows,
            passphrase,
        } = order.layout
        {
            if beside_windows {
                self.build_here(&evaluated.beside_windows_derivation)?;
                self.start(Stage::Build)?;
                self.build_here(&evaluated.system_derivation)?;
            }
            self.start(Stage::Format)?;
            self.format(&evaluated, &order.disk, beside_windows, &passphrase)?;
        }
        self.store_passwords(&hashes)?;

        self.start(Stage::Build)?;
        self.build_on_the_target(&evaluated.system_derivation)?;

        self.start(Stage::Install)?;
        self.install_system(&evaluated.system)?;

        self.start(Stage::Finish)?;
        self.finish(&order.machine, &evaluated)
    }

    fn start(&mut self, stage: Stage) -> Result<(), Error> {
        self.live.ports.interrupt.checkpoint()?;
        self.live.progress = Progress::at(stage);
        (self.live.show)(&self.live.progress)
    }

    fn check(&self, order: &Order) -> Result<Vec<(String, String)>, Error> {
        let Ports {
            storage, installer, ..
        } = self.live.ports;
        storage
            .install_dir(Path::new(WORK), 0o700)
            .map_err(ProviderFailure::of("create", Path::new(WORK)))?;
        storage
            .install_file(Path::new(LOG), b"", 0o600)
            .map_err(ProviderFailure::of("write", Path::new(LOG)))?;

        if let Layout::Create { beside_windows, .. } = &order.layout {
            let needed = if *beside_windows {
                self.config.minimum_memory_beside_windows
            } else {
                self.config.minimum_memory
            };
            machine_facts::refuse_low_memory(self.live.ports, needed)?;
            installer.resolve(&order.disk).map_err(Error::Bound)?;
        }
        if !network::is_online(self.live.ports, &self.config.online_check) {
            return Err(Error::Offline(self.config.online_check.clone()));
        }

        let mut hashes = Vec::new();
        for (user, password) in &order.passwords {
            let hash = installer.hash(password).map_err(Error::Bound)?;
            hashes.push((user.clone(), hash));
        }
        Ok(hashes)
    }

    fn evaluate(&self, host: &str) -> Result<Evaluated, Error> {
        let flake = format!("{REPOSITORY}#nixosConfigurations.\"{host}\"");
        let description = description();
        let args = [
            "eval",
            "--json",
            "--no-write-lock-file",
            &flake,
            "--apply",
            &description,
        ];
        let answer = self.live.capture(nix(&args))?;
        serde_json::from_str(&answer.stdout).map_err(Error::Evaluated)
    }

    fn build_here(&mut self, derivation: &str) -> Result<(), Error> {
        let build = Invocation::new("nix-store", &["--realise", derivation]);
        self.live.follow(&build)
    }

    fn build_on_the_target(&mut self, derivation: &str) -> Result<(), Error> {
        self.live.follow(&nix(&[
            "copy",
            "--derivation",
            "--no-check-sigs",
            "--to",
            TARGET_STORE,
            derivation,
        ]))?;
        let mut args = vec!["--realise", "--store", TARGET_STORE];
        args.extend(FROM_THE_LIVE_STORE);
        args.push(derivation);
        self.live.follow(&Invocation::new("nix-store", &args))
    }

    fn format(
        &mut self,
        evaluated: &Evaluated,
        disk: &str,
        beside_windows: bool,
        passphrase: &str,
    ) -> Result<(), Error> {
        let installer = self.live.ports.installer;
        let target = installer.resolve(disk).map_err(Error::Bound)?;
        let layout = layout_of(evaluated);

        self.ready = None;
        installer.release(&layout);
        self.layout = Some(layout.clone());
        installer
            .hand_over(&layout, &target, passphrase)
            .map_err(Error::Bound)?;
        let created = self
            .live
            .follow(&installer.layout_command(&layout, &target, beside_windows));
        self.live.ports.storage.remove(&layout.passphrase_file);
        created?;

        self.ready = Some(ReadyDisk {
            disk: disk.to_owned(),
            beside_windows,
            users: Vec::new(),
        });
        Ok(())
    }

    fn store_passwords(&mut self, hashes: &[(String, String)]) -> Result<(), Error> {
        let installer = self.live.ports.installer;
        installer.store_passwords(hashes).map_err(Error::Bound)?;
        if let Some(ready) = &mut self.ready {
            ready
                .users
                .extend(hashes.iter().map(|(user, _)| user.clone()));
        }
        Ok(())
    }

    fn install_system(&mut self, system: &str) -> Result<(), Error> {
        let installer = self.live.ports.installer;
        let recorded = self.live.follow(&installer.hardware_command());
        if let Err(error @ (Error::Interrupted(_) | Error::Terminal(_))) = recorded {
            return Err(error);
        }
        self.live.follow(&installer.install_command(system))
    }

    fn finish(&mut self, machine: &Machine, evaluated: &Evaluated) -> Result<(), Error> {
        network::keep_profile(self.live.ports)?;

        let home = Home::new(
            machine.user(),
            evaluated.checkout.as_deref(),
            evaluated.wipes_home,
        );
        repository::hand_to(&mut self.live, &home)?;
        self.live.capture(Invocation::new("sync", &[]))?;
        self.live.ports.installer.release(&layout_of(evaluated));
        Ok(())
    }

    fn release(&self) {
        if let Some(layout) = &self.layout {
            self.live.ports.installer.release(layout);
        }
    }
}

fn layout_of(evaluated: &Evaluated) -> TargetLayout {
    TargetLayout {
        system: evaluated.system.clone(),
        disko: evaluated.disko.clone(),
        beside_windows: evaluated.beside_windows.clone(),
        luks_name: evaluated.luks_name.clone(),
        passphrase_file: evaluated.passphrase_file.clone(),
        target_link: PathBuf::from(TARGET_LINK),
    }
}

fn nix(args: &[&str]) -> Invocation {
    Invocation::new("nix", &[&NIX_FEATURES as &[&str], args].concat())
}
