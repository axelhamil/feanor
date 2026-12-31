use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Revision(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("\"{0}\" is not a git revision")]
pub struct RevisionInvalid(String);

impl Revision {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Revision {
    type Err = RevisionInvalid;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.is_empty()
            || text.starts_with('-')
            || text.trim() != text
            || text.contains(char::is_control)
        {
            return Err(RevisionInvalid(text.to_owned()));
        }
        Ok(Self(text.to_owned()))
    }
}

impl Display for Revision {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revision_rejects_empty_control_characters_outer_spaces_and_options() {
        for text in [
            "",
            " ",
            " a",
            "a ",
            "a\n",
            "a\nb",
            "a\tb",
            "-d",
            "--output=/etc/passwd",
        ] {
            assert!(text.parse::<Revision>().is_err(), "{text:?}");
        }
        for text in [
            "b123456",
            "v1.2.3",
            "origin/main",
            "abc-dirty",
            "HEAD@{1 second ago}",
        ] {
            assert_eq!(text.parse::<Revision>().unwrap().as_str(), text);
        }
    }
}
