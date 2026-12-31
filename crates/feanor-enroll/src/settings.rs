use serde::Deserialize;

use feanor_kit::Settings;

pub const CONFIG_VARIABLE: &str = "FEANOR_ENROLL_CONFIG";
pub const RUNTIME_DIRECTORY_VARIABLE: &str = "RUNTIME_DIRECTORY";

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub luks_device: Option<String>,
    pub volume_key_description: Option<String>,
    pub pcrs: Option<String>,
}

impl Settings for Config {
    const VARIABLE: &'static str = CONFIG_VARIABLE;
    const UNSET_HINT: &'static str = "run the feanor this system installs";
}

#[cfg(test)]
mod tests {
    use std::fs;

    use feanor_kit::{ConfigError, Machine, load_settings};

    use super::*;

    #[test]
    fn a_field_the_config_does_not_know_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("enroll.json");
        fs::write(
            &path,
            r#"{"luksDevice": null, "volumeKeyDescription": null, "pcrs": null, "slot": 31}"#,
        )
        .unwrap();

        let error = load_settings::<Config>(&Machine::new(None), Some(&path)).unwrap_err();

        assert!(matches!(error, ConfigError::Invalid { .. }));
    }
}
