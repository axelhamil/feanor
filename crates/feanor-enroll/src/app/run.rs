use feanor_kit::ConfigError;

use crate::settings::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method<'a> {
    Tpm2,
    Fido2 { device: Option<&'a str> },
}

impl Method<'_> {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Tpm2 => "tpm2",
            Self::Fido2 { .. } => "fido2",
        }
    }
}

pub fn config_for(
    method: Method,
    loaded: Result<Config, ConfigError>,
) -> Result<Config, ConfigError> {
    match (loaded, method) {
        (Err(ConfigError::Unset { .. }), Method::Fido2 { .. }) => Ok(Config::default()),
        (loaded, _) => loaded,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use feanor_kit::{Machine, load_settings};

    use super::*;

    #[test]
    fn fido2_without_a_config_has_no_disk_to_default_to() {
        let config = config_for(
            Method::Fido2 { device: None },
            load_settings(&Machine::new(None), None),
        )
        .unwrap();

        assert_eq!(config, Config::default());
    }

    #[test]
    fn tpm2_without_a_config_is_refused() {
        let error = config_for(Method::Tpm2, load_settings(&Machine::new(None), None)).unwrap_err();

        assert_eq!(
            error.to_string(),
            "FEANOR_ENROLL_CONFIG is not set: run the feanor this system installs"
        );
    }

    #[test]
    fn fido2_with_an_unreadable_config_is_refused() {
        let path = Path::new("/nonexistent/enroll.json");

        let error = config_for(
            Method::Fido2 { device: None },
            load_settings(&Machine::new(None), Some(path)),
        )
        .unwrap_err();

        assert!(matches!(error, ConfigError::Read { .. }));
    }
}
