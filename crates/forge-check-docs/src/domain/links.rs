use crate::domain::model::Page;
use crate::domain::paths::{join, normalize, parent, percent_decode, percent_encode};

pub(crate) struct Target {
    pub path: String,
    pub fragment: Option<String>,
}

impl Target {
    pub(crate) fn parse(page: &Page, link: &str) -> Option<Self> {
        let link = link.trim();
        if link.is_empty() || has_scheme(link) {
            return None;
        }

        let (location, fragment) = match link.split_once('#') {
            Some((location, fragment)) => (location, Some(fragment.to_owned())),
            None => (link, None),
        };
        let location = location.split_once('?').map_or(location, |(path, _)| path);

        let path = if location.is_empty() {
            page.path.clone()
        } else if let Some(absolute) = location.strip_prefix('/') {
            normalize(&percent_decode(absolute))
        } else {
            normalize(&join(parent(&page.path), &percent_decode(location)))
        };

        Some(Self { path, fragment })
    }

    pub(crate) fn display(&self) -> String {
        match &self.fragment {
            Some(fragment) => format!("{}#{fragment}", percent_encode(&self.path)),
            None => percent_encode(&self.path),
        }
    }
}

fn has_scheme(link: &str) -> bool {
    let Some((scheme, _)) = link.split_once(':') else {
        return false;
    };
    let mut characters = scheme.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
}
