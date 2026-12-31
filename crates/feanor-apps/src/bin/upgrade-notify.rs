#![expect(clippy::disallowed_methods)]

use std::env;
use std::io;
use std::process::ExitCode;

use feanor_apps::upgrade_notify::{self, Paths};
use feanor_kit::Machine;

fn main() -> ExitCode {
    let home = env::var("HOME").unwrap_or_default();
    let xdg_state_home = env::var("XDG_STATE_HOME").ok();
    let paths = Paths::of_session(xdg_state_home.as_deref(), &home);
    let machine = Machine::new(None);
    ExitCode::from(upgrade_notify::run(
        &machine,
        &machine,
        &paths,
        &mut io::stderr(),
    ))
}
