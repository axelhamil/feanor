use crate::domain::choices::{Desktop, Toggle};
use crate::domain::event::NameRefusal;
use crate::domain::field::Field;
use crate::domain::order::Disk;
use crate::domain::progress::{Progress, Stage};
use crate::domain::region::{KEYBOARDS, REGIONS};
use crate::domain::texts::{Texts, texts};
use crate::domain::view::{Block, Row, View};
use crate::domain::wizard::{Message, Step, Wizard};
use crate::settings::LOG;

impl Wizard {
    pub(crate) fn view(&self) -> View {
        let words = texts(self.language());
        let (title, intro) = self.title_and_intro(words);
        let message = if self.waiting {
            words.waiting.to_owned()
        } else {
            self.message
                .as_ref()
                .map_or_default(|message| said(message, words))
        };
        View {
            header: format!("Fëanor {}", self.facts.version),
            title: title.to_owned(),
            position: self.position(),
            intro,
            blocks: self.blocks(words),
            message,
            help: self.help(words).to_owned(),
        }
    }

    fn position(&self) -> Option<(usize, usize)> {
        let step = match self.step {
            Step::WifiPassword => Step::Network,
            step => step,
        };
        let path = self.path();
        let index = path.iter().position(|on_path| *on_path == step)?;
        Some((index + 1, path.len()))
    }

    fn title_and_intro(&self, words: &Texts) -> (&'static str, String) {
        let (title, intro) = match self.step {
            Step::Machine => (words.machine_title, words.machine_intro),
            Step::Language => (words.language_title, words.language_intro),
            Step::Keyboard => (words.keyboard_title, words.keyboard_intro),
            Step::Network | Step::WifiPassword => (words.network_title, words.network_intro),
            Step::TimeZone => (words.zone_title, words.zone_intro),
            Step::You => (words.you_title, words.you_intro),
            Step::Desktop => (words.desktop_title, words.desktop_intro),
            Step::Options => (words.options_title, words.options_intro),
            Step::Disk => (words.disk_title, words.disk_intro),
            Step::Passphrase => (words.passphrase_title, words.passphrase_intro),
            Step::Passwords => (words.passwords_title, words.passwords_intro),
            Step::Summary => return (words.summary_title, self.fate_of_the_disk(words)),
            Step::Install => (words.install_title, words.install_intro),
            Step::Failed => {
                return (words.failed_title, words.failed_intro.replace("{log}", LOG));
            }
            Step::Done => (words.done_title, words.done_intro),
        };
        (title, intro.to_owned())
    }

    fn fate_of_the_disk(&self, words: &Texts) -> String {
        let fate = if self.disk_is_ready() {
            words.summary_ready
        } else if self.beside_windows() {
            words.summary_beside
        } else {
            words.summary_erase
        };
        let disk = self.answers.disk.as_ref();
        fate.replace("{disk}", disk.map_or("", |disk| disk.name.as_str()))
    }

    fn help(&self, words: &Texts) -> &'static str {
        match self.step {
            Step::Options => words.help_toggle,
            Step::WifiPassword | Step::You | Step::Passphrase | Step::Passwords => words.help_type,
            Step::Summary => words.help_summary,
            Step::Install => "",
            Step::Failed => words.help_failed,
            Step::Done => words.help_done,
            _ => words.help_choose,
        }
    }

    fn blocks(&self, words: &Texts) -> Vec<Block> {
        match self.step {
            Step::Machine => vec![self.list(self.machine_rows(words))],
            Step::Language => {
                let rows = REGIONS.iter().map(|region| Row::new(region.label, ""));
                vec![self.list(rows.collect())]
            }
            Step::Keyboard => {
                let rows = KEYBOARDS
                    .iter()
                    .map(|keyboard| Row::new(keyboard.label, keyboard.keymap));
                vec![
                    self.list(rows.collect()),
                    self.shown(words.keyboard_test, true),
                ]
            }
            Step::Network => vec![self.list(self.network_rows(words))],
            Step::WifiPassword => {
                vec![self.field(0, words.network_password, self.scratch.masked())]
            }
            Step::TimeZone => {
                let rows = self.zones().into_iter().map(|zone| Row::new(zone, ""));
                vec![
                    self.shown(words.zone_filter, true),
                    self.list(rows.collect()),
                ]
            }
            Step::You => self.you_fields(words),
            Step::Desktop => vec![self.list(desktop_rows(words))],
            Step::Options => vec![self.list(self.option_rows(words))],
            Step::Disk if self.disks.is_empty() && !self.waiting => {
                vec![Block::Text(vec![words.disk_none.to_owned()])]
            }
            Step::Disk => vec![self.list(self.disk_rows(words))],
            Step::Passphrase => {
                let passphrase = &self.answers.passphrase;
                vec![
                    self.field(0, words.passphrase, passphrase.first.masked()),
                    self.field(1, words.again, passphrase.again.masked()),
                ]
            }
            Step::Passwords => self.password_fields(words),
            Step::Summary => self.summary(words),
            Step::Install => progress_blocks(&self.progress, words),
            Step::Failed => vec![Block::Text(
                self.reason.lines().map(str::to_owned).collect(),
            )],
            Step::Done => Vec::new(),
        }
    }

    fn list(&self, rows: Vec<Row>) -> Block {
        let selected = Some(self.cursor).filter(|row| *row < rows.len());
        Block::List { rows, selected }
    }

    fn field(&self, row: usize, label: &str, value: String) -> Block {
        Block::Field {
            label: label.to_owned(),
            value,
            focused: self.cursor == row,
        }
    }

    fn shown(&self, label: &str, focused: bool) -> Block {
        Block::Field {
            label: label.to_owned(),
            value: self.scratch.text().to_owned(),
            focused,
        }
    }

    fn machine_rows(&self, words: &Texts) -> Vec<Row> {
        self.facts
            .hosts
            .iter()
            .map(|host| Row::new(host.name.as_str(), host.users.join(", ")))
            .chain([Row::new(words.machine_new, "")])
            .collect()
    }

    fn network_rows(&self, words: &Texts) -> Vec<Row> {
        self.networks
            .iter()
            .map(|network| Row::new(network.name.as_str(), format!("{} %", network.signal)))
            .chain([Row::new(words.network_again, "")])
            .collect()
    }

    fn you_fields(&self, words: &Texts) -> Vec<Block> {
        let answers = &self.answers;
        let masked = |again: bool| {
            let password = answers.passwords.first();
            password
                .map(|password| {
                    if again {
                        &password.again
                    } else {
                        &password.first
                    }
                })
                .map_or_default(Field::masked)
        };
        [
            (words.full_name, answers.full_name.text().to_owned()),
            (words.login, answers.login.text().to_owned()),
            (words.password, masked(false)),
            (words.again, masked(true)),
            (words.machine_name, answers.host.text().to_owned()),
        ]
        .into_iter()
        .enumerate()
        .map(|(row, (label, value))| self.field(row, label, value))
        .collect()
    }

    fn password_fields(&self, words: &Texts) -> Vec<Block> {
        self.users()
            .iter()
            .zip(&self.answers.passwords)
            .enumerate()
            .flat_map(|(index, (user, password))| {
                let label = format!("{} ({user})", words.password);
                [
                    self.field(index * 2, &label, password.first.masked()),
                    self.field(index * 2 + 1, words.again, password.again.masked()),
                ]
            })
            .collect()
    }

    fn option_rows(&self, words: &Texts) -> Vec<Row> {
        self.toggles()
            .into_iter()
            .map(|toggle| {
                let mark = if self.answers.options.is_on(toggle) {
                    'x'
                } else {
                    ' '
                };
                let (name, detail) = named(toggle, words);
                Row::new(format!("[{mark}] {name}"), detail)
            })
            .collect()
    }

    fn disk_rows(&self, words: &Texts) -> Vec<Row> {
        self.disks
            .iter()
            .map(|disk| {
                Row::new(
                    format!("{}  {}", disk.name, disk.description),
                    held(disk, words),
                )
            })
            .collect()
    }

    fn summary(&self, words: &Texts) -> Vec<Block> {
        let editable = self.editable();
        let on_the_field = self.cursor == editable.len();
        let rows = editable
            .iter()
            .map(|step| self.summary_row(*step, words))
            .collect();
        let short_name = self.answers.disk.as_ref().map_or("", Disk::short_name);
        vec![
            self.list(rows),
            self.shown(
                &words.summary_confirm.replace("{disk}", short_name),
                on_the_field,
            ),
        ]
    }

    fn summary_row(&self, step: Step, words: &Texts) -> Row {
        let answers = &self.answers;
        let (label, value) = match step {
            Step::Machine => {
                let carried = self.carried.as_ref().map(|host| host.name.clone());
                (
                    words.machine_title,
                    carried.unwrap_or_else(|| words.machine_new.to_owned()),
                )
            }
            Step::Language => (words.language_title, answers.region.label.to_owned()),
            Step::Keyboard => (words.keyboard_title, answers.keyboard.label.to_owned()),
            Step::TimeZone => (words.zone_title, answers.zone.clone()),
            Step::You => (
                words.you_title,
                format!(
                    "{} ({}), {}",
                    answers.full_name.text(),
                    answers.login.text(),
                    answers.host.text()
                ),
            ),
            Step::Desktop => (
                words.desktop_title,
                presented(answers.desktop, words).0.to_owned(),
            ),
            Step::Options => (words.options_title, self.chosen_options(words)),
            _ => {
                let disk = answers.disk.as_ref();
                (
                    words.disk_title,
                    disk.map_or_default(|disk| format!("{}  {}", disk.name, disk.description)),
                )
            }
        };
        Row::new(label, value)
    }

    fn chosen_options(&self, words: &Texts) -> String {
        let chosen: Vec<&str> = self
            .toggles()
            .into_iter()
            .filter(|toggle| self.answers.options.is_on(*toggle))
            .map(|toggle| named(toggle, words).0)
            .collect();
        if chosen.is_empty() {
            return words.nothing.to_owned();
        }
        chosen.join(", ")
    }
}

fn said(message: &Message, words: &Texts) -> String {
    let text = match message {
        Message::Empty => words.needs_text,
        Message::Different => words.needs_same,
        Message::Refused(NameRefusal::FullName) => words.needs_full_name,
        Message::Refused(NameRefusal::Login) => words.needs_login,
        Message::Refused(NameRefusal::Host) => words.needs_host,
        Message::Refused(NameRefusal::HostTaken) => words.host_taken,
        Message::WrongDiskName => words.needs_disk_name,
        Message::KeyboardRefused => words.keyboard_failed,
        Message::NotOnline(network) => {
            return words.network_failed.replace("{network}", network);
        }
    };
    text.to_owned()
}

fn named(toggle: Toggle, words: &Texts) -> (&'static str, &'static str) {
    match toggle {
        Toggle::SecureBoot => ("Secure Boot", words.secure_boot_detail),
        Toggle::Windows => (words.windows, words.windows_detail),
        Toggle::Nvidia => ("NVIDIA", words.nvidia_detail),
    }
}

fn presented(desktop: Desktop, words: &Texts) -> (&'static str, &'static str) {
    match desktop {
        Desktop::Terminal => (words.terminal, words.terminal_detail),
        Desktop::Hyprland => ("Hyprland", words.hyprland_detail),
        Desktop::Plasma => ("Plasma", words.plasma_detail),
        Desktop::Gnome => ("GNOME", words.gnome_detail),
        Desktop::Cosmic => ("COSMIC", words.cosmic_detail),
    }
}

fn desktop_rows(words: &Texts) -> Vec<Row> {
    Desktop::ALL
        .into_iter()
        .map(|desktop| {
            let (name, detail) = presented(desktop, words);
            Row::new(name, detail)
        })
        .collect()
}

fn held(disk: &Disk, words: &Texts) -> String {
    if disk.partitions.is_empty() {
        return words.disk_empty.to_owned();
    }
    disk.partitions.join(", ")
}

fn progress_blocks(progress: &Progress, words: &Texts) -> Vec<Block> {
    let rows = Stage::ALL
        .into_iter()
        .map(|stage| Row::new(doing(stage, words), ""))
        .collect();
    let selected = Stage::ALL
        .into_iter()
        .position(|stage| stage == progress.stage);
    let gauge = progress.count.percent().map(Block::Gauge);
    [Block::List { rows, selected }]
        .into_iter()
        .chain(gauge)
        .chain([Block::Text(vec![progress.line.clone()])])
        .collect()
}

fn doing(stage: Stage, words: &Texts) -> &'static str {
    match stage {
        Stage::Check => words.stage_check,
        Stage::Write => words.stage_write,
        Stage::Evaluate => words.stage_evaluate,
        Stage::Format => words.stage_format,
        Stage::Build => words.stage_build,
        Stage::Install => words.stage_install,
        Stage::Finish => words.stage_finish,
    }
}
