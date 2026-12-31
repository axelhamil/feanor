use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Number;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlakyRun {
    pub passed: bool,
    pub seconds: Number,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlakyRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    pub runs: Vec<FlakyRun>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlakyHistory {
    #[serde(default)]
    pub tree: Option<String>,
    pub checks: BTreeMap<String, FlakyRecord>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::json_or_none;

    #[test]
    fn a_flaky_history_needs_its_checks_and_typed_runs() {
        let valid: Option<FlakyHistory> = json_or_none(Some(
            r#"{"checks":{"/nix/store/a.drv":{"check":"a","system":"x","runs":[{"passed":true,"seconds":12}]}}}"#,
        ));
        let valid = valid.unwrap();
        assert_eq!(valid.tree, None);
        assert_eq!(
            serde_json::to_string(&valid.checks["/nix/store/a.drv"]).unwrap(),
            r#"{"check":"a","system":"x","runs":[{"passed":true,"seconds":12}]}"#
        );
        for text in [
            r#"{"tree":null}"#,
            r#"{"tree":1,"checks":{}}"#,
            r#"{"checks":{"d":{"runs":[{"passed":"yes","seconds":1}]}}}"#,
            r#"{"checks":{"d":{"runs":[{"passed":true}]}}}"#,
        ] {
            assert_eq!(json_or_none::<FlakyHistory>(Some(text)), None, "{text}");
        }
    }
}
