#![expect(clippy::disallowed_methods)]

use std::env;

use serde::de::DeserializeOwned;

use super::json::json_or_none;

#[must_use]
pub fn env_json<T: DeserializeOwned>(name: &str) -> Option<T> {
    json_or_none(env::var(name).ok().as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::HostChecks;

    #[test]
    fn an_unset_variable_is_none() {
        assert_eq!(env_json::<HostChecks>("FORGE_CI_NEVER_SET_IN_A_TEST"), None);
    }
}
