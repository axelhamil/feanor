use std::collections::VecDeque;
use std::ops::ControlFlow::{self, Break, Continue};

use feanor_kit::interrupt::SIGINT;
use feanor_kit::{Exit, Invocation};

use crate::app::ports::{Ports, Screens};
use crate::app::{install, machine_facts, network};
use crate::domain::event::{Effect, Event};
use crate::domain::order::Order;
use crate::domain::progress::Progress;
use crate::domain::wizard::Wizard;
use crate::error::Error;
use crate::settings::SetupConfig;

pub fn setup(
    config: &SetupConfig,
    ports: &Ports,
    screens: &mut dyn Screens,
) -> Result<Exit, Error> {
    machine_facts::refuse_low_memory(ports, config.minimum_memory)?;
    let mut session = Session {
        config,
        ports,
        screens,
        wizard: Wizard::new(machine_facts::read(config, ports)),
    };
    let mut asked = VecDeque::new();
    loop {
        session.draw()?;
        let next = match asked.pop_front() {
            Some(effect) => session.perform(effect)?,
            None => Continue(Event::Pressed(session.screens.key()?)),
        };
        match next {
            Continue(event) => asked.extend(session.wizard.on(event)),
            Break(exit) => return Ok(exit),
        }
    }
}

struct Session<'s, 'p> {
    config: &'s SetupConfig,
    ports: &'s Ports<'p>,
    screens: &'s mut dyn Screens,
    wizard: Wizard,
}

impl Session<'_, '_> {
    fn draw(&mut self) -> Result<(), Error> {
        self.screens
            .draw(&self.wizard.view())
            .map_err(Error::Terminal)
    }

    fn perform(&mut self, effect: Effect) -> Result<ControlFlow<Exit, Event>, Error> {
        let (config, ports) = (self.config, self.ports);
        let event = match effect {
            Effect::ApplyKeyboard(keymap) => {
                let loaded = ports.commands.run(&Invocation::new("loadkeys", &[&keymap]));
                Event::KeyboardApplied(loaded.is_ok_and(|answer| answer.succeeded()))
            }
            Effect::FindNetworks => {
                let online = network::is_online(ports, &config.online_check);
                let found = if online {
                    Vec::new()
                } else {
                    network::find(ports)
                };
                Event::NetworksFound { online, found }
            }
            Effect::Join(network, password) => {
                let joined = network::join(ports, &network, &password)?;
                Event::Joined(joined && network::is_online(ports, &config.online_check))
            }
            Effect::CheckNames(machine) => {
                let refusal = ports.writer.refusal(&config.source, &machine);
                Event::NamesChecked(refusal.map_err(Error::Bound)?)
            }
            Effect::FindDisks => Event::DisksFound(ports.installer.disks().map_err(Error::Bound)?),
            Effect::Install(order) => self.install(order)?,
            Effect::Restart => return self.restart().map(Break),
            Effect::Quit => return Ok(Break(Exit::Signal(SIGINT))),
        };
        self.ports.interrupt.checkpoint()?;
        Ok(Continue(event))
    }

    fn install(&mut self, order: Order) -> Result<Event, Error> {
        let ready = self.wizard.ready.take();
        let (wizard, screens) = (&mut self.wizard, &mut self.screens);
        let mut show = |progress: &Progress| {
            wizard.progress.clone_from(progress);
            screens.draw(&wizard.view()).map_err(Error::Terminal)
        };
        install::install(self.config, self.ports, order, ready, &mut show)
    }

    fn restart(&self) -> Result<Exit, Error> {
        let reboot = Invocation::new("systemctl", &["reboot"]);
        self.ports
            .commands
            .run(&reboot)
            .map_err(Error::NotStarted)?;
        Ok(Exit::Success)
    }
}
