use std::io;

use forge_kit::{Commands, Storage, Terminal};

pub struct Context {
    pub ci: bool,
    pub gh: Option<String>,
}

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub storage: &'a dyn Storage,
    pub terminal: &'a mut dyn Terminal,
    pub out: &'a mut dyn io::Write,
    pub err: &'a mut dyn io::Write,
}
