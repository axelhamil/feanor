use std::io;

use feanor_kit::{Commands, Interactive, Storage};

pub struct Context {
    pub ci: bool,
    pub gh: Option<String>,
}

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub storage: &'a dyn Storage,
    pub terminal: &'a mut dyn Interactive,
    pub out: &'a mut dyn io::Write,
}
