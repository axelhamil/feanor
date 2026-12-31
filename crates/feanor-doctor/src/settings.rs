use std::path::PathBuf;

use serde::Deserialize;

use feanor_contracts::auto_upgrade::{HISTORY_FILE, STATE_FILE};
use feanor_kit::Settings;

pub const CONFIG_FILE: &str = "/etc/feanor/doctor.json";
pub const CONFIG_VARIABLE: &str = "FEANOR_DOCTOR_CONFIG";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub secure_boot: bool,
    pub luks_device: Option<PathBuf>,
    pub btrbk_calendar: Option<String>,
    pub snapshot_dir: PathBuf,
    pub snapshot_subvolumes: Vec<String>,
    pub update_flake: Option<PathBuf>,
    pub auto_upgrade_state: Option<PathBuf>,
    pub deploy_signers: usize,
    pub wiped_root: bool,
    pub ephemeral_paths: Vec<PathBuf>,
}

impl Settings for Config {
    const VARIABLE: &'static str = CONFIG_VARIABLE;
    const UNSET_HINT: &'static str = "run the feanor this system installs";
}

impl Config {
    #[must_use]
    pub fn upgrade_state(&self) -> Option<PathBuf> {
        self.auto_upgrade_state
            .as_ref()
            .map(|dir| dir.join(STATE_FILE))
    }

    #[must_use]
    pub fn upgrade_history(&self) -> Option<PathBuf> {
        self.auto_upgrade_state
            .as_ref()
            .map(|dir| dir.join(HISTORY_FILE))
    }
}
