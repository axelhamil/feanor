use std::collections::BTreeMap;

use serde::Deserialize;

use feanor_kit::Settings;

pub const CONFIG_VARIABLE: &str = "FEANOR_AGENT_CONFIG";

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub flake: Option<String>,
    pub default: Option<String>,
    pub agents: Vec<Agent>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Agent {
    pub name: String,
    pub title: String,
    pub program: String,
    pub arguments: Vec<String>,
    pub environment: BTreeMap<String, String>,
}

impl Settings for Config {
    const VARIABLE: &'static str = CONFIG_VARIABLE;
    const UNSET_HINT: &'static str = "this machine has no agent; add feanor.apps.agents to the apps of its host file, name one in agents.installed, then run feanor update";
}
