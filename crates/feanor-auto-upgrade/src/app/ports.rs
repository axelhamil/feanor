use feanor_kit::{Accounts, Clock, Commands, Files, Storage, Streams};

pub struct Ports<'a> {
    pub commands: &'a dyn Commands,
    pub streams: &'a dyn Streams,
    pub clock: &'a dyn Clock,
    pub accounts: &'a dyn Accounts,
    pub files: &'a dyn Files,
    pub storage: &'a dyn Storage,
}
