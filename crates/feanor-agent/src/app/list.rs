use crate::error::Error;
use crate::settings::{Agent, Config};

pub fn listing(config: &Config) -> Result<String, Error> {
    if config.agents.is_empty() {
        return Err(Error::NoneInstalled);
    }

    Ok(config
        .agents
        .iter()
        .map(|agent| line(agent, config.default.as_deref()))
        .collect())
}

fn line(agent: &Agent, default: Option<&str>) -> String {
    let mark = if default == Some(agent.name.as_str()) {
        " (default)"
    } else {
        ""
    };
    format!("{}: {}{mark}\n", agent.name, agent.title)
}
