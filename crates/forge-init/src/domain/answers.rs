use std::path::Path;

use forge_kit::{Pattern, PatternInvalid};

pub(crate) const EXAMPLE_PERSON: &str = "alice";
pub(crate) const PERSON_TEMPLATE: &str = "modules/users/alice/default.nix";
pub(crate) const HOSTS_INDEX: &str = "modules/hosts/default.nix";
pub(crate) const PEOPLE_INDEX: &str = "modules/users/default.nix";

pub(crate) const SYSTEMS: [&str; 2] = ["x86_64-linux", "aarch64-linux"];

pub(crate) static LOCALE: Pattern = Pattern::new(r"^[a-z]{2,3}_[A-Z]{2}\.UTF-8$");
pub(crate) static WORD: Pattern = Pattern::new(r"^[A-Za-z0-9_+./-]+$");
pub(crate) static HOST_NAME: Pattern =
    Pattern::new(r"^[A-Za-z0-9]([A-Za-z0-9_-]{0,61}[A-Za-z0-9])?$");
pub(crate) static LOGIN: Pattern = Pattern::new(r"^[a-z_][a-z0-9_-]{0,31}$");
pub(crate) static EMAIL: Pattern =
    Pattern::new(r#"^[^[:space:][:cntrl:]"]+@[^[:space:][:cntrl:]"]+$"#);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Example {
    #[default]
    Desktop,
    Server,
    Pi,
}

impl Example {
    pub(crate) const ALL: [Self; 3] = [Self::Desktop, Self::Server, Self::Pi];

    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|example| example.name() == name)
    }

    pub(crate) fn suggested_for(system: &str) -> Self {
        if system == "aarch64-linux" {
            return Self::Pi;
        }
        Self::Desktop
    }

    pub(crate) fn names() -> String {
        Self::ALL.map(Self::name).join(" ")
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Desktop => "example",
            Self::Server => "example-server",
            Self::Pi => "example-pi",
        }
    }

    pub(crate) fn file(self) -> &'static str {
        match self {
            Self::Desktop => "modules/hosts/example/default.nix",
            Self::Server => "modules/hosts/example-server/default.nix",
            Self::Pi => "modules/hosts/example-pi/default.nix",
        }
    }

    pub(crate) fn system(self) -> &'static str {
        match self {
            Self::Desktop | Self::Server => "x86_64-linux",
            Self::Pi => "aarch64-linux",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Answers {
    pub host: String,
    pub example: Example,
    pub system: String,
    pub login: String,
    pub full_name: String,
    pub email: String,
    pub time_zone: String,
    pub keyboard: String,
    pub locale: String,
    pub keep_server: bool,
    pub keep_pi: bool,
}

#[must_use]
pub(crate) fn detected_time_zone(localtime: &Path) -> String {
    let zone = localtime.to_string_lossy();
    match zone.rsplit_once("/zoneinfo/") {
        Some((_, name)) => name.to_owned(),
        None => "UTC".to_owned(),
    }
}

pub(crate) fn detected_locale(language: &str) -> Result<String, PatternInvalid> {
    let language = language.replacen(".utf8", ".UTF-8", 1);
    if LOCALE.is_match(&language)? {
        return Ok(language);
    }
    Ok("en_US.UTF-8".to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AnswerRejected {
    #[error(
        "a host name has 1 to 63 letters, digits, - and _, and starts and ends with a letter or digit"
    )]
    HostName,
    #[error(
        "modules/hosts/{0} already exists: pick another host name, init never overwrites a host"
    )]
    HostTaken(String),
    #[error("the system is one of: {}", SYSTEMS.join(" "))]
    System,
    #[error("the example is one of: {}", Example::names())]
    Example,
    #[error(
        "a login has at most 32 lowercase letters, digits, - and _, and starts with a letter or _"
    )]
    Login,
    #[error("modules/users/{0} already exists: pick another login, init never overwrites a person")]
    LoginTaken(String),
    #[error("a non-empty value on one line")]
    Text,
    #[error("an email such as alice@example.org, or nothing")]
    Email,
    #[error("letters, digits and _ + . / - only")]
    Word,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    Host,
    Example,
    System,
    Login,
    Text,
    Email,
    Word,
}

impl Check {
    pub(crate) fn rejection(self, value: &str) -> Result<Option<AnswerRejected>, PatternInvalid> {
        let unless = |valid: bool, rejected| (!valid).then_some(rejected);
        let rejected = match self {
            Self::Host => unless(HOST_NAME.is_match(value)?, AnswerRejected::HostName),
            Self::System => unless(SYSTEMS.contains(&value), AnswerRejected::System),
            Self::Example => unless(Example::named(value).is_some(), AnswerRejected::Example),
            Self::Login => unless(LOGIN.is_match(value)?, AnswerRejected::Login),
            Self::Text => unless(is_one_line(value), AnswerRejected::Text),
            Self::Email => unless(
                value.is_empty() || EMAIL.is_match(value)?,
                AnswerRejected::Email,
            ),
            Self::Word => unless(WORD.is_match(value)?, AnswerRejected::Word),
        };
        Ok(rejected)
    }
}

fn is_one_line(value: &str) -> bool {
    !value.is_empty() && !value.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_zone_and_locale_are_read_from_the_machine() {
        assert_eq!(
            detected_time_zone(Path::new("/nix/store/x/share/zoneinfo/America/New_York")),
            "America/New_York"
        );
        assert_eq!(detected_time_zone(Path::new("/etc/localtime")), "UTC");
        assert_eq!(detected_locale("fr_FR.utf8").unwrap(), "fr_FR.UTF-8");
        assert_eq!(detected_locale("C.UTF-8").unwrap(), "en_US.UTF-8");
    }
}
