use std::mem;

use crate::domain::answers::{Answers, NewPassword};
use crate::domain::choices::{Desktop, Processor, Toggle};
use crate::domain::event::{Effect, Event, Key, NameRefusal, Stopped};
use crate::domain::field::Field;
use crate::domain::order::{CarriedHost, Disk, Layout, Machine, Order, ReadyDisk};
use crate::domain::progress::{Progress, Stage};
use crate::domain::region::{KEYBOARDS, Language, REGIONS};
use crate::domain::wifi::{Network, Security};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Machine,
    Language,
    Keyboard,
    Network,
    WifiPassword,
    TimeZone,
    You,
    Desktop,
    Options,
    Disk,
    Passphrase,
    Passwords,
    Summary,
    Install,
    Failed,
    Done,
}

const NEW_MACHINE: &[Step] = &[
    Step::Language,
    Step::Keyboard,
    Step::Network,
    Step::TimeZone,
    Step::You,
    Step::Desktop,
    Step::Options,
    Step::Disk,
    Step::Passphrase,
    Step::Summary,
];

const CARRIED_MACHINE: &[Step] = &[
    Step::Network,
    Step::Disk,
    Step::Passphrase,
    Step::Passwords,
    Step::Summary,
];

const PASSWORD_ROW: usize = 2;
const HOST_ROW: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Heading {
    Forward,
    Back,
}

pub(crate) struct Facts {
    pub version: String,
    pub hosts: Vec<CarriedHost>,
    pub zones: Vec<String>,
    pub has_nvidia: bool,
    pub processor: Option<Processor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Empty,
    Different,
    Refused(NameRefusal),
    WrongDiskName,
    KeyboardRefused,
    NotOnline(String),
}

pub(crate) struct Wizard {
    pub facts: Facts,
    pub answers: Answers,
    pub carried: Option<CarriedHost>,
    pub step: Step,
    pub cursor: usize,
    pub message: Option<Message>,
    pub waiting: bool,
    pub networks: Vec<Network>,
    pub disks: Vec<Disk>,
    pub scratch: Field,
    pub reason: String,
    pub progress: Progress,
    network: Option<Network>,
    online: bool,
    pub ready: Option<ReadyDisk>,
    from_summary: bool,
    heading: Heading,
    asked: Vec<Effect>,
}

impl Wizard {
    pub(crate) fn new(facts: Facts) -> Self {
        let step = if facts.hosts.is_empty() {
            Step::Language
        } else {
            Step::Machine
        };
        Self {
            facts,
            answers: Answers::default(),
            carried: None,
            step,
            cursor: 0,
            message: None,
            waiting: false,
            networks: Vec::new(),
            disks: Vec::new(),
            scratch: Field::default(),
            reason: String::new(),
            progress: Progress::at(Stage::Check),
            network: None,
            online: false,
            ready: None,
            from_summary: false,
            heading: Heading::Forward,
            asked: Vec::new(),
        }
    }

    pub(crate) fn on(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Pressed(key) => self.press(key),
            Event::KeyboardApplied(applied) => {
                self.message = (!applied).then_some(Message::KeyboardRefused);
            }
            Event::NetworksFound { online, found } => self.networks_found(online, found),
            Event::Joined(joined) => self.joined(joined),
            Event::NamesChecked(refusal) => self.names_checked(refusal),
            Event::DisksFound(disks) => self.disks_found(disks),
            Event::Installed => self.enter(Step::Done),
            Event::Stopped(stopped) => self.stopped(stopped),
        }
        self.waiting = self.asked.iter().any(Effect::takes_time);
        mem::take(&mut self.asked)
    }

    pub(crate) fn language(&self) -> Language {
        self.carried.as_ref().map_or_else(
            || self.answers.language(),
            |host| Language::of_locale(&host.locale),
        )
    }

    pub(crate) fn path(&self) -> Vec<Step> {
        let offered = !self.facts.hosts.is_empty();
        let steps = if self.carried.is_some() {
            CARRIED_MACHINE
        } else {
            NEW_MACHINE
        };
        offered
            .then_some(Step::Machine)
            .into_iter()
            .chain(steps.iter().copied())
            .filter(|step| *step == self.step || !self.is_settled(*step))
            .collect()
    }

    fn is_settled(&self, step: Step) -> bool {
        match step {
            Step::Network => self.online,
            Step::Passphrase => self.disk_is_ready(),
            _ => false,
        }
    }

    pub(crate) fn disk_is_ready(&self) -> bool {
        self.ready.as_ref().is_some_and(|ready| {
            let same_disk = self.answers.disk.as_ref().map(|disk| &disk.name) == Some(&ready.disk);
            same_disk && ready.beside_windows == self.beside_windows()
        })
    }

    pub(crate) fn beside_windows(&self) -> bool {
        let Some(host) = &self.carried else {
            return self.answers.options.windows;
        };
        host.dual_boot && self.answers.disk.as_ref().is_some_and(Disk::holds_windows)
    }

    pub(crate) fn users(&self) -> Vec<String> {
        self.carried.as_ref().map_or_else(
            || vec![self.answers.login.text().to_owned()],
            |host| host.users.clone(),
        )
    }

    fn has_stored_password(&self, user: &str) -> bool {
        let ready = self.ready.as_ref().filter(|_| self.disk_is_ready());
        ready.is_some_and(|ready| ready.has_password_of(user))
    }

    fn passwords(&self) -> &[NewPassword] {
        &self.answers.passwords
    }

    fn lacks_a_password(&self) -> bool {
        let users = self.users();
        users.iter().enumerate().any(|(row, user)| {
            let typed = self
                .passwords()
                .get(row)
                .is_some_and(|password| !password.is_empty());
            !typed && !self.has_stored_password(user)
        })
    }

    fn is_missing(&self, step: Step) -> bool {
        match step {
            Step::Network => !self.online,
            Step::You => self.answers.login.text().is_empty() || self.lacks_a_password(),
            Step::Disk => self.answers.disk.is_none(),
            Step::Passphrase => self.answers.passphrase.is_empty(),
            Step::Passwords => self.lacks_a_password(),
            _ => false,
        }
    }

    fn first_missing(&self) -> Option<Step> {
        self.path().into_iter().find(|step| self.is_missing(*step))
    }

    fn forward(&mut self) {
        self.heading = Heading::Forward;
        if self.from_summary {
            let next = self.first_missing().unwrap_or(Step::Summary);
            return self.enter(next);
        }
        let following = self
            .path()
            .into_iter()
            .skip_while(|step| *step != self.step)
            .nth(1);
        if let Some(step) = following {
            self.enter(step);
        }
    }

    fn back(&mut self) {
        self.heading = Heading::Back;
        match self.step {
            Step::WifiPassword => return self.enter(Step::Network),
            Step::Failed => return self.enter(Step::Summary),
            Step::Install | Step::Done => return,
            Step::Summary => self.from_summary = false,
            _ if self.from_summary => return self.enter(Step::Summary),
            _ => {}
        }
        let previous = self
            .path()
            .into_iter()
            .take_while(|step| *step != self.step)
            .last();
        if let Some(step) = previous {
            self.enter(step);
        }
    }

    fn enter(&mut self, step: Step) {
        self.step = step;
        self.message = None;
        self.scratch = Field::default();
        self.cursor = self.current_row();
        match step {
            Step::Keyboard => self.apply_keyboard(),
            Step::Network => self.asked.push(Effect::FindNetworks),
            Step::Disk => self.asked.push(Effect::FindDisks),
            Step::Summary => self.from_summary = true,
            _ => {}
        }
    }

    fn current_row(&self) -> usize {
        let answers = &self.answers;
        let row = match self.step {
            Step::Machine => self.facts.hosts.iter().position(|host| {
                self.carried
                    .as_ref()
                    .is_some_and(|carried| carried.name == host.name)
            }),
            Step::Language => REGIONS
                .iter()
                .position(|region| region.locale == answers.region.locale),
            Step::Keyboard => KEYBOARDS
                .iter()
                .position(|keyboard| keyboard.keymap == answers.keyboard.keymap),
            Step::TimeZone => self.zones().iter().position(|zone| *zone == answers.zone),
            Step::Desktop => Desktop::ALL
                .iter()
                .position(|desktop| *desktop == answers.desktop),
            Step::Disk => self
                .disks
                .iter()
                .position(|disk| Some(disk) == answers.disk.as_ref()),
            Step::Summary => Some(self.editable().len()),
            _ => None,
        };
        row.unwrap_or_default()
    }

    fn press(&mut self, key: Key) {
        self.message = None;
        match key {
            Key::Quit => self.asked.push(Effect::Quit),
            Key::Enter => self.confirm(),
            Key::Back => self.back(),
            Key::Up | Key::Previous => self.move_to(self.cursor.saturating_sub(1)),
            Key::Down | Key::Next => self.move_to(self.cursor + 1),
            Key::Typed(' ') if self.step == Step::Options => self.toggle(),
            Key::Typed(typed) => self.edit(|field| field.push(typed)),
            Key::Erase => self.edit(Field::erase),
        }
    }

    fn move_to(&mut self, row: usize) {
        let row = row.min(self.rows().saturating_sub(1));
        if row == self.cursor {
            return;
        }
        self.cursor = row;
        if self.step == Step::Keyboard {
            self.answers.keyboard = KEYBOARDS.get(row).unwrap_or(self.answers.keyboard);
            self.apply_keyboard();
        }
    }

    fn apply_keyboard(&mut self) {
        let keymap = self.answers.keyboard.keymap.to_owned();
        self.asked.push(Effect::ApplyKeyboard(keymap));
    }

    fn rows(&mut self) -> usize {
        match self.step {
            Step::Machine => self.facts.hosts.len() + 1,
            Step::Language => REGIONS.len(),
            Step::Keyboard => KEYBOARDS.len(),
            Step::Network => self.networks.len() + 1,
            Step::TimeZone => self.zones().len(),
            Step::Desktop => Desktop::ALL.len(),
            Step::Options => self.toggles().len(),
            Step::Disk => self.disks.len(),
            Step::Summary => self.editable().len() + 1,
            _ => self.fields().len(),
        }
    }

    fn fields(&mut self) -> Vec<&mut Field> {
        let answers = &mut self.answers;
        match self.step {
            Step::You => {
                let mut fields = vec![&mut answers.full_name, &mut answers.login];
                fields.extend(
                    answers
                        .passwords
                        .iter_mut()
                        .take(1)
                        .flat_map(NewPassword::fields),
                );
                fields.push(&mut answers.host);
                fields
            }
            Step::Passwords => answers
                .passwords
                .iter_mut()
                .flat_map(NewPassword::fields)
                .collect(),
            Step::Passphrase => answers.passphrase.fields().into(),
            Step::Keyboard | Step::WifiPassword | Step::TimeZone | Step::Summary => {
                vec![&mut self.scratch]
            }
            _ => Vec::new(),
        }
    }

    fn edit(&mut self, change: impl FnOnce(&mut Field)) {
        let row = match self.step {
            Step::Keyboard | Step::TimeZone | Step::Summary => 0,
            _ => self.cursor,
        };
        if let Some(field) = self.fields().into_iter().nth(row) {
            change(field);
        }
        match self.step {
            Step::TimeZone => self.cursor = 0,
            Step::Summary => self.cursor = self.editable().len(),
            _ => {}
        }
    }

    fn toggle(&mut self) {
        if let Some(toggle) = self.toggles().get(self.cursor) {
            self.answers.options.switch(*toggle);
        }
    }

    pub(crate) fn toggles(&self) -> Vec<Toggle> {
        let nvidia = self.facts.has_nvidia.then_some(Toggle::Nvidia);
        [Toggle::SecureBoot, Toggle::Windows]
            .into_iter()
            .chain(nvidia)
            .collect()
    }

    pub(crate) fn zones(&self) -> Vec<&str> {
        let searched = self.scratch.text().to_lowercase().replace(' ', "_");
        self.facts
            .zones
            .iter()
            .map(String::as_str)
            .filter(|zone| zone.to_lowercase().contains(&searched))
            .collect()
    }

    pub(crate) fn editable(&self) -> Vec<Step> {
        self.path()
            .into_iter()
            .filter(|step| {
                !matches!(
                    step,
                    Step::Network | Step::Passphrase | Step::Passwords | Step::Summary
                )
            })
            .collect()
    }

    fn confirm(&mut self) {
        let is_a_form = matches!(self.step, Step::You | Step::Passphrase | Step::Passwords);
        if is_a_form && self.cursor + 1 < self.rows() {
            self.cursor += 1;
            return;
        }
        match self.step {
            Step::Machine => self.pick_machine(),
            Step::Language => self.pick_language(),
            Step::Keyboard | Step::Options => self.forward(),
            Step::Network => self.pick_network(),
            Step::WifiPassword => self.join_with_password(),
            Step::TimeZone => self.pick_zone(),
            Step::You => self.check_you(),
            Step::Desktop => self.pick_desktop(),
            Step::Disk => self.pick_disk(),
            Step::Passphrase => self.check_passphrase(),
            Step::Passwords => self.check_passwords(),
            Step::Summary => self.confirm_summary(),
            Step::Failed => self.try_again(),
            Step::Done => self.asked.push(Effect::Restart),
            Step::Install => {}
        }
    }

    fn refuse(&mut self, message: Message, row: usize) {
        self.message = Some(message);
        self.cursor = row;
    }

    fn pick_machine(&mut self) {
        let picked = self.facts.hosts.get(self.cursor).cloned();
        if picked != self.carried {
            let users = picked.as_ref().map_or(1, |host| host.users.len());
            self.answers.expect_passwords(users);
        }
        self.carried = picked;
        if let Some(host) = &self.carried {
            self.asked.push(Effect::ApplyKeyboard(host.keymap.clone()));
        }
        self.from_summary = false;
        self.forward();
    }

    fn pick_language(&mut self) {
        let picked = REGIONS
            .get(self.cursor)
            .filter(|region| region.locale != self.answers.region.locale);
        if let Some(region) = picked {
            self.answers.live_in(region);
        }
        self.forward();
    }

    fn networks_found(&mut self, online: bool, found: Vec<Network>) {
        self.online = online;
        self.networks = found;
        self.cursor = 0;
        if !online {
            return;
        }
        match self.heading {
            Heading::Forward => self.forward(),
            Heading::Back => self.back(),
        }
    }

    fn pick_network(&mut self) {
        let Some(network) = self.networks.get(self.cursor).cloned() else {
            return self.asked.push(Effect::FindNetworks);
        };
        self.network = Some(network.clone());
        if network.security == Security::Open {
            let nothing = Field::default().secret();
            return self.asked.push(Effect::Join(network, nothing));
        }
        self.enter(Step::WifiPassword);
    }

    fn join_with_password(&mut self) {
        if self.scratch.text().is_empty() {
            return self.refuse(Message::Empty, 0);
        }
        if let Some(network) = self.network.clone() {
            let password = self.scratch.secret();
            self.asked.push(Effect::Join(network, password));
        }
    }

    fn joined(&mut self, joined: bool) {
        self.online = joined;
        if joined {
            self.step = Step::Network;
            return self.forward();
        }
        let name = self.network.as_ref().map(|network| network.name.clone());
        self.message = Some(Message::NotOnline(name.unwrap_or_default()));
    }

    fn pick_zone(&mut self) {
        let picked = self.zones().get(self.cursor).map(|zone| (*zone).to_owned());
        if let Some(zone) = picked {
            self.answers.zone = zone;
            self.forward();
        }
    }

    fn pick_desktop(&mut self) {
        if let Some(desktop) = Desktop::ALL.get(self.cursor) {
            self.answers.desktop = *desktop;
        }
        self.forward();
    }

    fn check_you(&mut self) {
        let answers = &self.answers;
        let names = [
            (0, &answers.full_name),
            (1, &answers.login),
            (HOST_ROW, &answers.host),
        ];
        if let Some((row, _)) = names.iter().find(|(_, field)| field.text().is_empty()) {
            return self.refuse(Message::Empty, *row);
        }
        if let Some((message, row)) = self.wrong_password() {
            return self.refuse(message, PASSWORD_ROW + row);
        }
        let machine = self.answers.new_machine(self.facts.processor);
        self.asked.push(Effect::CheckNames(machine));
    }

    fn wrong_password(&self) -> Option<(Message, usize)> {
        let users = self.users();
        self.passwords()
            .iter()
            .zip(&users)
            .enumerate()
            .find_map(|(index, (password, user))| {
                let message = if !password.agrees() {
                    Message::Different
                } else if password.is_empty() && !self.has_stored_password(user) {
                    Message::Empty
                } else {
                    return None;
                };
                Some((message, index * 2))
            })
    }

    fn names_checked(&mut self, refusal: Option<NameRefusal>) {
        let Some(refusal) = refusal else {
            return self.forward();
        };
        let row = match refusal {
            NameRefusal::FullName => 0,
            NameRefusal::Login => 1,
            NameRefusal::Host | NameRefusal::HostTaken => HOST_ROW,
        };
        self.refuse(Message::Refused(refusal), row);
    }

    fn disks_found(&mut self, disks: Vec<Disk>) {
        self.disks = disks;
        self.cursor = self.current_row();
    }

    fn pick_disk(&mut self) {
        let Some(disk) = self.disks.get(self.cursor).cloned() else {
            return self.asked.push(Effect::FindDisks);
        };
        self.answers.disk = Some(disk);
        self.forward();
    }

    fn check_passphrase(&mut self) {
        let passphrase = &self.answers.passphrase;
        if passphrase.is_empty() {
            return self.refuse(Message::Empty, 0);
        }
        if !passphrase.agrees() {
            return self.refuse(Message::Different, 0);
        }
        self.forward();
    }

    fn check_passwords(&mut self) {
        match self.wrong_password() {
            Some((message, row)) => self.refuse(message, row),
            None => self.forward(),
        }
    }

    fn confirm_summary(&mut self) {
        if let Some(step) = self.editable().get(self.cursor) {
            return self.enter(*step);
        }
        if let Some(step) = self.first_missing() {
            return self.enter(step);
        }
        let Some(disk) = &self.answers.disk else {
            return;
        };
        let typed = self.scratch.text().trim();
        let named = typed == disk.name || typed == disk.short_name();
        if !named && !self.disk_is_ready() {
            let row = self.cursor;
            return self.refuse(Message::WrongDiskName, row);
        }
        self.install();
    }

    fn install(&mut self) {
        let Some(disk) = self.answers.disk.clone() else {
            return;
        };
        let layout = if self.disk_is_ready() {
            Layout::Ready
        } else {
            Layout::Create {
                beside_windows: self.beside_windows(),
                passphrase: self.answers.passphrase.take(),
            }
        };
        let users = self.users();
        let passwords = users
            .iter()
            .cloned()
            .zip(self.answers.passwords.iter_mut().map(NewPassword::take))
            .filter(|(_, password)| !password.is_empty())
            .collect();
        self.answers.passphrase.take();
        let machine = match &self.carried {
            Some(host) => Machine::Carried {
                host: host.name.clone(),
                user: users.into_iter().next().unwrap_or_default(),
            },
            None => Machine::New(self.answers.new_machine(self.facts.processor)),
        };
        self.progress = Progress::at(Stage::Check);
        self.enter(Step::Install);
        self.asked.push(Effect::Install(Order {
            machine,
            disk: disk.name,
            layout,
            passwords,
        }));
    }

    fn stopped(&mut self, stopped: Stopped) {
        self.online = stopped.online;
        self.ready = stopped.ready;
        self.reason = stopped.reason;
        self.from_summary = true;
        self.enter(Step::Failed);
    }

    fn try_again(&mut self) {
        self.heading = Heading::Forward;
        match self.first_missing() {
            Some(step) => self.enter(step),
            None if self.disk_is_ready() => self.install(),
            None => self.enter(Step::Summary),
        }
    }
}
