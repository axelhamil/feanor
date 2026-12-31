#![expect(clippy::disallowed_methods)]

use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::app::open::Launch;

#[must_use]
pub fn become_agent(launch: &Launch) -> io::Error {
    Command::new(&launch.agent.program)
        .args(&launch.agent.arguments)
        .envs(&launch.agent.environment)
        .current_dir(launch.repository)
        .exec()
}
