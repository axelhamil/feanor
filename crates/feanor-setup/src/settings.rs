use std::path::PathBuf;

use feanor_kit::Settings;
use serde::Deserialize;

use crate::domain::order::CarriedHost;

pub const CONFIG_VARIABLE: &str = "FEANOR_SETUP_CONFIG";
pub(crate) const WORK: &str = "/run/feanor-setup";
pub(crate) const REPOSITORY: &str = "/run/feanor-setup/repository";
pub(crate) const LOG: &str = "/run/feanor-setup/install.log";
pub(crate) const TARGET_LINK: &str = "/run/feanor-setup/disk";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetupConfig {
    pub source: PathBuf,
    pub upstream: String,
    pub version: String,
    pub online_check: String,
    pub minimum_memory: u64,
    pub minimum_memory_beside_windows: u64,
    pub hosts: Vec<CarriedHost>,
}

impl Settings for SetupConfig {
    const VARIABLE: &'static str = CONFIG_VARIABLE;
    const UNSET_HINT: &'static str = "feanor setup runs from the guided ISO; on an installer of one host, run feanor install, and in a checkout, nix run .#init";
}
