use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Badge {
    #[serde(rename = "schemaVersion")]
    pub schema_version: u8,
    pub label: String,
    pub message: String,
    pub color: String,
}

impl Badge {
    #[must_use]
    pub fn new(label: &str, message: &str, color: &str) -> Self {
        Self {
            schema_version: 1,
            label: label.to_owned(),
            message: message.to_owned(),
            color: color.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_is_a_shields_endpoint() {
        let badge =
            serde_json::to_string(&Badge::new("checks", "3/3 passing", "brightgreen")).unwrap();
        assert_eq!(
            badge,
            r#"{"schemaVersion":1,"label":"checks","message":"3/3 passing","color":"brightgreen"}"#
        );
    }
}
