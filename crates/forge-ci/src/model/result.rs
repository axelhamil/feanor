use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::check_key::CheckKey;
use super::status::Status;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct BootTime {
    pub total: Option<f64>,
    pub userspace: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CheckResult {
    #[serde(default)]
    pub check: String,
    #[serde(default)]
    pub system: String,
    #[serde(default)]
    pub outcome: Option<Status>,
    #[serde(default)]
    pub excerpt: Vec<String>,
    #[serde(default, rename = "bootTime")]
    pub boot_time: Option<BootTime>,
    #[serde(default)]
    pub screenshots: Vec<String>,
}

#[must_use]
pub(super) fn by_key(results: &[CheckResult]) -> HashMap<CheckKey, &CheckResult> {
    results
        .iter()
        .map(|result| (CheckKey::new(&result.system, &result.check), result))
        .collect()
}
