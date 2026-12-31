use serde::de::DeserializeOwned;

#[must_use]
pub fn json_or_none<T: DeserializeOwned>(text: Option<&str>) -> Option<T> {
    serde_json::from_str(text?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{HostChecks, PlannedJob, SkippedJob};

    #[test]
    fn json_of_the_expected_type_is_kept() {
        let planned: Option<Vec<PlannedJob>> =
            json_or_none(Some(r#"[{"check":"docs","system":"x86_64-linux"}]"#));
        assert_eq!(planned.unwrap()[0].check, "docs");
        let hosts: Option<HostChecks> = json_or_none(Some(r#"{"example":["example-boots"]}"#));
        assert_eq!(hosts.unwrap()["example"], ["example-boots"]);
    }

    #[test]
    fn absent_empty_malformed_or_mistyped_json_is_none() {
        for text in [
            None,
            Some(""),
            Some("  "),
            Some("null"),
            Some("[1,"),
            Some(r#"{"a":1}"#),
        ] {
            assert_eq!(json_or_none::<Vec<SkippedJob>>(text), None, "{text:?}");
        }
        assert_eq!(json_or_none::<HostChecks>(Some("[]")), None);
    }
}
