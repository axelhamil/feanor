#![expect(clippy::disallowed_methods)]

use crate::error::coded::Coded;
use std::borrow::Cow;
use std::sync::OnceLock;

use regex::{CaptureMatches, Captures, Regex};

pub struct Pattern {
    source: Cow<'static, str>,
    compiled: OnceLock<Result<Regex, regex::Error>>,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid pattern {source_text}: {error}")]
pub struct PatternInvalid {
    source_text: Cow<'static, str>,
    error: regex::Error,
}

impl Pattern {
    #[must_use]
    pub const fn new(source: &'static str) -> Self {
        Self {
            source: Cow::Borrowed(source),
            compiled: OnceLock::new(),
        }
    }

    #[must_use]
    pub fn whole(source: &str) -> Self {
        Self {
            source: Cow::Owned(format!("^(?s:{source})$")),
            compiled: OnceLock::new(),
        }
    }

    pub fn is_match(&self, text: &str) -> Result<bool, PatternInvalid> {
        Ok(self.compiled()?.is_match(text))
    }

    pub fn captures<'t>(&self, text: &'t str) -> Result<Option<Captures<'t>>, PatternInvalid> {
        Ok(self.compiled()?.captures(text))
    }

    pub fn captures_iter<'p, 't>(
        &'p self,
        text: &'t str,
    ) -> Result<CaptureMatches<'p, 't>, PatternInvalid> {
        Ok(self.compiled()?.captures_iter(text))
    }

    fn compiled(&self) -> Result<&Regex, PatternInvalid> {
        self.compiled
            .get_or_init(|| Regex::new(&self.source))
            .as_ref()
            .map_err(|error| PatternInvalid {
                source_text: self.source.clone(),
                error: error.clone(),
            })
    }
}

impl Coded for PatternInvalid {
    fn code(&self) -> &'static str {
        "PATTERN_INVALID"
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use feanor_testkit::statics_declared_under;

    use super::*;
    use crate::git::remote::{GITHUB_URL, PLAIN_HTTPS};

    const ALL: &[&Pattern] = &[&GITHUB_URL, &PLAIN_HTTPS];

    #[test]
    fn every_constant_pattern_compiles() {
        for pattern in ALL {
            assert!(pattern.is_match("").is_ok(), "{}", pattern.source);
        }
    }

    #[test]
    fn every_static_pattern_of_the_crate_is_listed() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");

        assert_eq!(statics_declared_under(&source).unwrap(), ALL.len());
    }

    #[test]
    fn an_invalid_pattern_is_an_error_not_a_miss() {
        assert!(Pattern::new("(").is_match("x").is_err());
    }

    #[test]
    fn a_valid_pattern_matches_and_captures() {
        let pattern = Pattern::new(r"^a(b+)$");

        assert_eq!(pattern.is_match("abb").ok(), Some(true));
        assert_eq!(pattern.is_match("ac").ok(), Some(false));
        let captured = pattern
            .captures("abbb")
            .unwrap()
            .and_then(|captures| captures.get(1).map(|group| group.as_str()));
        assert_eq!(captured, Some("bbb"));
    }

    #[test]
    fn a_whole_pattern_matches_the_text_from_end_to_end() {
        let pattern = Pattern::whole("a|b.+");

        for (text, matches) in [("a", true), ("bcd", true), ("ab", false), ("xa", false)] {
            assert_eq!(pattern.is_match(text).ok(), Some(matches), "{text}");
        }
    }

    #[test]
    fn an_invalid_pattern_names_itself() {
        let error = Pattern::new("(").is_match("x").unwrap_err();

        assert!(error.to_string().starts_with("invalid pattern ("));
    }
}
