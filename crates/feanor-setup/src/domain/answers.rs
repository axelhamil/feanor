use feanor_contracts::machine::NewMachine;

use crate::domain::choices::{Desktop, Options, Processor, imports};
use crate::domain::field::{Field, Secret};
use crate::domain::order::Disk;
use crate::domain::region::{AMERICAN, KEYBOARDS, Keyboard, Language, QWERTY, Region};

const PROPOSED_NAME: &str = "feanor";

#[derive(Default)]
pub(crate) struct NewPassword {
    pub first: Field,
    pub again: Field,
}

impl NewPassword {
    pub(crate) fn is_empty(&self) -> bool {
        self.first.text().is_empty()
    }

    pub(crate) fn agrees(&self) -> bool {
        self.first.text() == self.again.text()
    }

    pub(crate) fn fields(&mut self) -> [&mut Field; 2] {
        [&mut self.first, &mut self.again]
    }

    pub(crate) fn take(&mut self) -> Secret {
        let secret = self.first.secret();
        *self = Self::default();
        secret
    }
}

pub(crate) struct Answers {
    pub region: &'static Region,
    pub keyboard: &'static Keyboard,
    pub zone: String,
    pub full_name: Field,
    pub login: Field,
    pub host: Field,
    pub desktop: Desktop,
    pub options: Options,
    pub disk: Option<Disk>,
    pub passphrase: NewPassword,
    pub passwords: Vec<NewPassword>,
}

impl Default for Answers {
    fn default() -> Self {
        Self {
            region: &AMERICAN,
            keyboard: &QWERTY,
            zone: AMERICAN.time_zone.to_owned(),
            full_name: Field::default(),
            login: Field::default(),
            host: Field::holding(PROPOSED_NAME),
            desktop: Desktop::default(),
            options: Options::default(),
            disk: None,
            passphrase: NewPassword::default(),
            passwords: vec![NewPassword::default()],
        }
    }
}

impl Answers {
    pub(crate) fn language(&self) -> Language {
        Language::of_locale(self.region.locale)
    }

    pub(crate) fn live_in(&mut self, region: &'static Region) {
        self.region = region;
        region.time_zone.clone_into(&mut self.zone);
        self.keyboard = KEYBOARDS
            .iter()
            .find(|keyboard| keyboard.keymap == region.keymap)
            .unwrap_or(&QWERTY);
    }

    pub(crate) fn expect_passwords(&mut self, users: usize) {
        self.passwords.clear();
        self.passwords.resize_with(users, NewPassword::default);
    }

    pub(crate) fn new_machine(&self, processor: Option<Processor>) -> NewMachine {
        let login = self.login.text();
        let imports = imports(self.desktop, self.options, processor);
        NewMachine {
            host: self.host.text().to_owned(),
            login: login.to_owned(),
            full_name: self.full_name.text().to_owned(),
            time_zone: self.zone.clone(),
            locale: self.region.locale.to_owned(),
            layout: self.keyboard.layout.to_owned(),
            keymap: self.keyboard.keymap.to_owned(),
            checkout: format!("/home/{login}/feanor"),
            on: imports.on,
            off: imports.off,
        }
    }
}
