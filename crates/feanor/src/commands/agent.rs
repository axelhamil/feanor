#![expect(clippy::disallowed_methods)]

use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use feanor_agent::{self as agent, Config, Error};
use feanor_kit::process::privilege::runs_as_root;
use feanor_kit::{Exit, Machine, load_settings};

use super::finish;

pub(crate) fn agent_command(name: Option<&str>, list: bool) -> ExitCode {
    finish("feanor agent", run(name, list))
}

fn run(name: Option<&str>, list: bool) -> Result<Exit, Error> {
    let machine = Machine::new(None);
    let path = env::var_os(agent::CONFIG_VARIABLE).map(PathBuf::from);
    let config: Config = load_settings(&machine, path.as_deref())?;

    if list {
        let _ = io::stdout().write_all(agent::listing(&config)?.as_bytes());
        return Ok(Exit::Success);
    }

    let launch = agent::launch(&config, name, runs_as_root(), &machine)?;
    let failure = agent::become_agent(&launch);

    Err(Error::Start {
        title: launch.agent.title.clone(),
        source: failure,
    })
}
