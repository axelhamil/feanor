use std::sync::LazyLock;

use feanor_kit::{Coded, Pattern, PatternInvalid};
use serde::Deserialize;

static TABLE: LazyLock<Result<Table, serde_json::Error>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../mirror-urls.json")));

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Table {
    fetchable: Vec<Whole>,
    over_ssh: Vec<Whole>,
    scp_like: Whole,
}

#[derive(Deserialize)]
#[serde(from = "String")]
struct Whole(Pattern);

impl From<String> for Whole {
    fn from(source: String) -> Self {
        Self(Pattern::whole(&source))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlClass {
    Fetchable,
    OverSsh,
    Cleartext,
}

#[derive(Debug, thiserror::Error)]
pub enum UrlsInvalid {
    #[error("invalid mirror-urls.json: {0}")]
    Table(&'static serde_json::Error),
    #[error(transparent)]
    Pattern(#[from] PatternInvalid),
}

impl Coded for UrlsInvalid {
    fn code(&self) -> &'static str {
        match self {
            Self::Table(_) => "MIRROR_URLS_INVALID",
            Self::Pattern(error) => error.code(),
        }
    }
}

pub fn classify(url: &str) -> Result<UrlClass, UrlsInvalid> {
    let table = table()?;
    if any(&table.fetchable, url)? {
        return Ok(UrlClass::Fetchable);
    }
    if any(&table.over_ssh, url)? || scp_like(url)?.is_some() {
        return Ok(UrlClass::OverSsh);
    }
    Ok(UrlClass::Cleartext)
}

pub fn scp_like(url: &str) -> Result<Option<(&str, &str)>, UrlsInvalid> {
    if url.contains("://") {
        return Ok(None);
    }
    let Some(captures) = table()?.scp_like.0.captures(url)? else {
        return Ok(None);
    };
    let group = |index: usize| captures.get(index).map(|found| found.as_str());
    Ok(group(2).zip(group(3)))
}

fn table() -> Result<&'static Table, UrlsInvalid> {
    TABLE.as_ref().map_err(UrlsInvalid::Table)
}

fn any(patterns: &[Whole], url: &str) -> Result<bool, PatternInvalid> {
    for pattern in patterns {
        if pattern.0.is_match(url)? {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Examples {
        accepted: Vec<String>,
        over_ssh: Vec<String>,
        cleartext: Vec<String>,
    }

    #[test]
    fn every_example_gets_its_class() {
        let examples: Examples = serde_json::from_str(include_str!(
            "../../tests/fixtures/mirror-urls-examples.json"
        ))
        .unwrap();

        for (urls, class) in [
            (examples.accepted, UrlClass::Fetchable),
            (examples.over_ssh, UrlClass::OverSsh),
            (examples.cleartext, UrlClass::Cleartext),
        ] {
            assert!(!urls.is_empty(), "{class:?}");
            for url in urls {
                assert_eq!(classify(&url).unwrap(), class, "{url}");
            }
        }
    }

    #[test]
    fn every_code_maps_to_its_exit() {
        let table: &'static serde_json::Error =
            Box::leak(Box::new(serde_json::from_str::<u8>("").unwrap_err()));
        let pattern = Pattern::new("(").is_match("").unwrap_err();

        let codes = [UrlsInvalid::Table(table), pattern.into()]
            .map(|error| (error.code(), error.exit().code()));

        assert_eq!(codes, [("MIRROR_URLS_INVALID", 1), ("PATTERN_INVALID", 1)]);
    }

    #[test]
    fn a_class_needs_the_whole_url() {
        for url in ["", "/", "https://", "x https://example.org/x.git"] {
            assert_eq!(classify(url).unwrap(), UrlClass::Cleartext, "{url:?}");
        }
    }

    #[test]
    fn scp_like_never_matches_a_url_with_a_scheme() {
        assert_eq!(scp_like("http://example.org:80/x.git").unwrap(), None);
        assert_eq!(
            scp_like("git@example.org:alice/x.git").unwrap(),
            Some(("example.org", "alice/x.git"))
        );
    }
}
