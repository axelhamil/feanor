use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Security {
    Open,
    Wpa,
    Wpa3,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Network {
    pub name: String,
    pub signal: String,
    pub security: Security,
}

pub(crate) const PROFILE_ID: &str = "8f0c2a52-6c0e-4c43-9d5b-0f1a7a3b51fe";

pub(crate) fn networks(nmcli_terse: &str) -> Vec<Network> {
    let mut found: Vec<Network> = Vec::new();
    for network in nmcli_terse.lines().filter_map(network) {
        if !found.iter().any(|known| known.name == network.name) {
            found.push(network);
        }
    }
    found
}

fn network(line: &str) -> Option<Network> {
    let mut fields = split_terse(line).into_iter();
    let (name, signal, security) = (fields.next()?, fields.next()?, fields.next()?);
    let asks_for_an_account = security.contains("802.1X");
    if name.is_empty() || asks_for_an_account {
        return None;
    }
    let security = match security.as_str() {
        "" | "--" => Security::Open,
        "WPA3" => Security::Wpa3,
        _ => Security::Wpa,
    };
    Some(Network {
        name,
        signal,
        security,
    })
}

fn split_terse(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        let kept = match character {
            ':' => {
                fields.push(String::new());
                continue;
            }
            '\\' => characters.next(),
            _ => Some(character),
        };
        if let Some(field) = fields.last_mut() {
            field.extend(kept);
        }
    }
    fields
}

pub(crate) fn profile(network: &Network, password: &str) -> String {
    let name = &network.name;
    let ssid = name.bytes().fold(String::new(), |mut list, byte| {
        let _ = write!(list, "{byte};");
        list
    });
    let key_management = match network.security {
        Security::Open => "",
        Security::Wpa => "wpa-psk",
        Security::Wpa3 => "sae",
    };
    let mut profile = format!(
        "[connection]\nid={}\nuuid={PROFILE_ID}\ntype=wifi\n\n[wifi]\nmode=infrastructure\nssid={ssid}\n\n",
        escaped(name)
    );
    if !key_management.is_empty() {
        let _ = write!(
            profile,
            "[wifi-security]\nkey-mgmt={key_management}\npsk={}\n\n",
            escaped(password)
        );
    }
    profile.push_str("[ipv4]\nmethod=auto\n\n[ipv6]\nmethod=auto\n");
    profile
}

fn escaped(value: &str) -> String {
    let text = value.trim_start_matches(' ');
    let spaces = "\\s".repeat(value.len() - text.len());
    let text: String = text
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    format!("{spaces}{}", text.replace('\\', "\\\\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_network_is_listed_once_without_those_that_need_an_account() {
        let found = networks(
            "Home\\: 5G:82:WPA2\nHome\\: 5G:40:WPA2\n:70:WPA2\nCafe:60:\nWork:50:WPA2 802.1X\nNew:30:WPA3\n",
        );

        let listed: Vec<(&str, Security)> = found
            .iter()
            .map(|network| (network.name.as_str(), network.security))
            .collect();
        assert_eq!(
            listed,
            [
                ("Home: 5G", Security::Wpa),
                ("Cafe", Security::Open),
                ("New", Security::Wpa3),
            ]
        );
    }

    #[test]
    fn a_password_with_a_backslash_or_a_leading_space_is_kept_as_typed() {
        let network = Network {
            name: "a;b".to_owned(),
            signal: String::new(),
            security: Security::Wpa,
        };

        let profile = profile(&network, " p\\w");

        assert!(profile.contains("\nssid=97;59;98;\n"), "{profile}");
        assert!(profile.contains("\npsk=\\sp\\\\w\n"), "{profile}");
    }
}
