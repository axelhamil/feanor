use std::path::Path;

use forge_kit::{Pattern, PatternInvalid};

pub(crate) const TEMPLATE: &str = "modules/hosts/example/default.nix";
pub(crate) const EXAMPLE_PERSON: &str = "alice";
pub(crate) const PERSON_TEMPLATE: &str = "modules/users/alice/default.nix";
pub(crate) const HOSTS_INDEX: &str = "modules/hosts/default.nix";
pub(crate) const PEOPLE_INDEX: &str = "modules/users/default.nix";

pub(crate) const SYSTEMS: [&str; 2] = ["x86_64-linux", "aarch64-linux"];
pub(crate) const PROFILES: [&str; 4] = ["desktop", "laptop", "server", "pi"];

pub(crate) static LIST_ITEM: Pattern = Pattern::new(r#"^ *(# )?"([^"]+)"( # (.*))?$"#);
pub(crate) static LOCALE: Pattern = Pattern::new(r"^[a-z]{2,3}_[A-Z]{2}\.UTF-8$");
pub(crate) static WORD: Pattern = Pattern::new(r"^[A-Za-z0-9_+./-]+$");
pub(crate) static HOST_NAME: Pattern =
    Pattern::new(r"^[A-Za-z0-9]([A-Za-z0-9_-]{0,61}[A-Za-z0-9])?$");
pub(crate) static LOGIN: Pattern = Pattern::new(r"^[a-z_][a-z0-9_-]{0,31}$");
pub(crate) static EMAIL: Pattern =
    Pattern::new(r#"^[^[:space:][:cntrl:]"]+@[^[:space:][:cntrl:]"]+$"#);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Answers {
    pub host: String,
    pub system: String,
    pub profile: String,
    pub login: String,
    pub full_name: String,
    pub email: String,
    pub time_zone: String,
    pub keyboard: String,
    pub locale: String,
    pub features: Vec<String>,
    pub hardware: Vec<String>,
    pub apps: Vec<String>,
    pub keep_server: bool,
    pub keep_pi: bool,
}

#[must_use]
pub(crate) fn words(list: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in list.split(|c: char| c == ',' || c.is_whitespace()) {
        if !word.is_empty() && !words.iter().any(|seen| seen == word) {
            words.push(word.to_owned());
        }
    }
    words
}

pub(crate) fn list_block(
    template: &str,
    block: &str,
) -> Result<Vec<(String, String)>, PatternInvalid> {
    let start = format!("{block} = [");
    let mut entries = Vec::new();
    let mut inside = false;
    for line in template.lines() {
        if !inside {
            inside = line.trim_start_matches(' ') == start;
            continue;
        }
        if line.trim_start_matches(' ').starts_with("];") {
            break;
        }
        if let Some(captures) = LIST_ITEM.captures(line)? {
            let name = captures.get(2).map_or("", |m| m.as_str());
            let description = captures.get(4).map_or("", |m| m.as_str());
            entries.push((name.to_owned(), description.to_owned()));
        }
    }
    Ok(entries)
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

#[must_use]
pub(crate) fn default_features(profile: &str, system: &str, known: &[String]) -> String {
    let mut wanted: Vec<&str> = match profile {
        "desktop" | "laptop" => vec!["disk", "plymouth", "greetd", "nix-ld", "printing"],
        "server" => vec!["disk", "ssh"],
        "pi" => vec!["ssh"],
        _ => Vec::new(),
    };
    if system == "x86_64-linux" && profile != "pi" {
        wanted.push("secure-boot");
    }
    known
        .iter()
        .filter(|feature| wanted.contains(&feature.as_str()))
        .cloned()
        .collect::<Vec<_>>()
        .join(" ")
}

#[must_use]
pub(crate) fn default_hardware(profile: &str) -> &'static str {
    match profile {
        "desktop" | "laptop" => "firmware audio bluetooth",
        "pi" => "raspberry-pi-5",
        _ => "",
    }
}

#[must_use]
pub(crate) fn default_apps(profile: &str) -> &'static str {
    match profile {
        "desktop" | "laptop" => {
            "hyprland waybar fuzzel kitty mako lock upgrade-notify direnv firefox"
        }
        _ => "",
    }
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
    #[error("the profile is one of: {}", PROFILES.join(" "))]
    Profile,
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
    #[error("unknown feature \"{feature}\"; known: {}", known.join(" "))]
    UnknownFeature { feature: String, known: Vec<String> },
    #[error("\"{0}\" is not a module or package name")]
    Name(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    Host,
    System,
    Profile,
    Login,
    Text,
    Email,
    Word,
    Features,
    Names,
}

impl Check {
    pub(crate) fn rejection(
        self,
        value: &str,
        known_features: &[String],
    ) -> Result<Option<AnswerRejected>, PatternInvalid> {
        let unless = |valid: bool, rejected| (!valid).then_some(rejected);
        let rejected = match self {
            Self::Host => unless(HOST_NAME.is_match(value)?, AnswerRejected::HostName),
            Self::System => unless(SYSTEMS.contains(&value), AnswerRejected::System),
            Self::Profile => unless(PROFILES.contains(&value), AnswerRejected::Profile),
            Self::Login => unless(LOGIN.is_match(value)?, AnswerRejected::Login),
            Self::Text => unless(is_one_line(value), AnswerRejected::Text),
            Self::Email => unless(
                value.is_empty() || EMAIL.is_match(value)?,
                AnswerRejected::Email,
            ),
            Self::Word => unless(WORD.is_match(value)?, AnswerRejected::Word),
            Self::Features => unknown_feature(value, known_features),
            Self::Names => invalid_name(value)?,
        };
        Ok(rejected)
    }
}

fn is_one_line(value: &str) -> bool {
    !value.is_empty() && !value.chars().any(char::is_control)
}

fn unknown_feature(list: &str, known: &[String]) -> Option<AnswerRejected> {
    let feature = words(list)
        .into_iter()
        .find(|feature| !known.contains(feature))?;
    Some(AnswerRejected::UnknownFeature {
        feature,
        known: known.to_vec(),
    })
}

fn invalid_name(list: &str) -> Result<Option<AnswerRejected>, PatternInvalid> {
    for name in words(list) {
        if !WORD.is_match(&name)? {
            return Ok(Some(AnswerRejected::Name(name)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_split_on_commas_and_spaces_and_keep_the_first_of_each_name() {
        assert_eq!(words(" disk,ssh  docker,,disk "), ["disk", "ssh", "docker"]);
    }

    #[test]
    fn default_features_follow_the_order_of_the_example_host() {
        let known: Vec<String> = list_block(crate::app::fake::HOST, "features")
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect();

        assert_eq!(
            default_features("laptop", "x86_64-linux", &known),
            "disk secure-boot plymouth greetd nix-ld printing"
        );
        assert_eq!(
            default_features("server", "aarch64-linux", &known),
            "disk ssh"
        );
        assert_eq!(default_features("pi", "x86_64-linux", &known), "ssh");
    }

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
