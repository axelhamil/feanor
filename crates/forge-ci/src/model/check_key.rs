use std::fmt;

use serde::Deserialize;

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(transparent)]
pub struct CheckKey(String);

impl CheckKey {
    #[must_use]
    pub fn new(system: &str, check: &str) -> Self {
        Self(format!("{system}.{check}"))
    }

    #[must_use]
    pub fn system(&self) -> &str {
        self.0
            .split_once('.')
            .map_or(self.0.as_str(), |(system, _)| system)
    }
}

impl fmt::Display for CheckKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_joins_the_system_and_the_check_with_a_dot() {
        assert_eq!(
            CheckKey::new("x86_64-linux", "example-boots").to_string(),
            "x86_64-linux.example-boots"
        );
    }

    #[test]
    fn a_check_key_splits_on_the_first_dot() {
        for (attr, system) in [
            ("x86_64-linux.docs", "x86_64-linux"),
            ("x86_64-linux.group.docs", "x86_64-linux"),
            ("x86_64-linux", "x86_64-linux"),
            ("", ""),
        ] {
            let key: CheckKey = serde_json::from_value(attr.into()).unwrap();
            assert_eq!(key.system(), system, "{attr}");
        }
    }
}
