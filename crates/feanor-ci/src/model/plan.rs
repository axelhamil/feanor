use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedJob {
    pub check: String,
    pub system: String,
    #[serde(default)]
    pub runner: String,
    #[serde(default)]
    pub vm: bool,
    #[serde(default, rename = "baseInput")]
    pub base_input: Option<String>,
    #[serde(default)]
    pub timeout: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedJob {
    pub check: String,
    pub system: String,
    #[serde(default)]
    pub vm: bool,
    #[serde(default)]
    pub reason: SkipReason,
}

const CACHED: &str = "cached";
const COMPILES_A_KERNEL: &str = "compiles a kernel";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum SkipReason {
    Cached,
    CompilesAKernel,
    Other(String),
}

impl SkipReason {
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Cached => CACHED,
            Self::CompilesAKernel => COMPILES_A_KERNEL,
            Self::Other(reason) => reason,
        }
    }
}

impl Default for SkipReason {
    fn default() -> Self {
        Self::Other(String::new())
    }
}

impl From<String> for SkipReason {
    fn from(reason: String) -> Self {
        match reason.as_str() {
            CACHED => Self::Cached,
            COMPILES_A_KERNEL => Self::CompilesAKernel,
            _ => Self::Other(reason),
        }
    }
}

impl From<SkipReason> for String {
    fn from(reason: SkipReason) -> Self {
        reason.as_str().to_owned()
    }
}

impl fmt::Display for SkipReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

pub type HostChecks = BTreeMap<String, Vec<String>>;

pub type Descriptions = BTreeMap<String, String>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_planned_job_keeps_the_field_order_and_null_base_input_of_the_plan() {
        let job = PlannedJob {
            check: "docs".to_owned(),
            system: "x86_64-linux".to_owned(),
            runner: "ubuntu-24.04".to_owned(),
            timeout: 60,
            ..PlannedJob::default()
        };
        assert_eq!(
            serde_json::to_string(&job).unwrap(),
            r#"{"check":"docs","system":"x86_64-linux","runner":"ubuntu-24.04","vm":false,"baseInput":null,"timeout":60}"#
        );
    }

    #[test]
    fn a_skip_reason_is_written_back_as_it_was_read() {
        for (text, reason) in [
            ("cached", SkipReason::Cached),
            ("compiles a kernel", SkipReason::CompilesAKernel),
            ("later", SkipReason::Other("later".to_owned())),
        ] {
            let read: SkipReason = serde_json::from_value(text.into()).unwrap();
            assert_eq!(read, reason);
            assert_eq!(serde_json::to_value(&read).unwrap(), text);
        }
    }
}
