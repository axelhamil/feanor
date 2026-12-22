use std::ffi::OsString;

pub const USAGE: &str = "Usage: nix run .#init -- [options]

Copies an example host to modules/hosts/<host>/default.nix and the example person to
modules/users/<login>/default.nix, writes your values in them, removes the examples and
stages the result. Asks for every answer not given as an option.

  --host NAME            host name: 1 to 63 letters, digits, - and _, starting and ending with a letter or digit
  --example EXAMPLE      the host to copy: example, a desktop (default), example-server or example-pi (default for aarch64-linux)
  --system SYSTEM        x86_64-linux or aarch64-linux (default: the one of the example)
  --login LOGIN          your login name, and the name of your person in modules/users
  --full-name NAME       your full name
  --email EMAIL          your email, used by git; empty for none
  --time-zone ZONE       such as Europe/Paris (default: this machine's)
  --keyboard LAYOUT      such as fr (default: us)
  --locale LOCALE        such as fr_FR.UTF-8 (default: en_US.UTF-8)
  --keep-server          keep the example-server host
  --keep-pi              keep the example-pi host
  --yes                  ask nothing: use the defaults, fail on a missing answer
  -h, --help             show this help

Then edit your host: it turns on what the example turns on, wipe-home aside. Comment out the
imports your machine does not need, its hardware first, and uncomment the ones it does. Your
person file holds your apps, your shell and your SSH keys.
";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Flags {
    pub host: String,
    pub example: String,
    pub system: String,
    pub login: String,
    pub full_name: String,
    pub email: Option<String>,
    pub time_zone: String,
    pub keyboard: String,
    pub locale: String,
    pub keep_server: bool,
    pub keep_pi: bool,
    pub yes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    Run(Box<Flags>),
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("{0} needs a value")]
    Missing(String),
    #[error("unknown option {0} (see --help)")]
    Unknown(String),
}

const VALUED: [&str; 9] = [
    "--host",
    "--example",
    "--system",
    "--login",
    "--full-name",
    "--email",
    "--time-zone",
    "--keyboard",
    "--locale",
];

pub fn parse(args: &[OsString]) -> Result<Parsed, ParseError> {
    let mut flags = Flags::default();
    let mut args = args.iter().map(|arg| arg.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        let (option, inline) = match arg.split_once('=') {
            Some((option, value)) if option.starts_with("--") => {
                (option.to_owned(), Some(value.to_owned()))
            }
            _ => (arg.clone(), None),
        };
        let value = if VALUED.contains(&option.as_str()) {
            match inline {
                Some(value) => value,
                None => args
                    .next()
                    .ok_or_else(|| ParseError::Missing(option.clone()))?,
            }
        } else {
            String::new()
        };

        match option.as_str() {
            "--host" => flags.host = value,
            "--example" => flags.example = value,
            "--system" => flags.system = value,
            "--login" => flags.login = value,
            "--full-name" => flags.full_name = value,
            "--email" => flags.email = Some(value),
            "--time-zone" => flags.time_zone = value,
            "--keyboard" => flags.keyboard = value,
            "--locale" => flags.locale = value,
            "--keep-server" => flags.keep_server = true,
            "--keep-pi" => flags.keep_pi = true,
            "--yes" => flags.yes = true,
            "-h" | "--help" => return Ok(Parsed::Help),
            _ => return Err(ParseError::Unknown(option)),
        }
    }
    Ok(Parsed::Run(Box::new(flags)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Result<Parsed, ParseError> {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        parse(&args)
    }

    #[test]
    fn values_come_after_the_option_or_after_an_equal_sign_and_may_be_empty() {
        let Ok(Parsed::Run(flags)) = parsed(&[
            "--host=box",
            "--login",
            "bob",
            "--email=",
            "--example",
            "example-pi",
            "--keep-pi",
            "--yes=whatever",
        ]) else {
            panic!("the options were refused");
        };

        assert_eq!(flags.host, "box");
        assert_eq!(flags.login, "bob");
        assert_eq!(flags.email.as_deref(), Some(""));
        assert_eq!(flags.example, "example-pi");
        assert!(flags.keep_pi && flags.yes && !flags.keep_server);
    }

    #[test]
    fn a_missing_value_and_an_unknown_option_are_usage_errors() {
        assert_eq!(
            parsed(&["--host"]),
            Err(ParseError::Missing("--host".to_owned()))
        );
        assert_eq!(
            parsed(&["box"]).unwrap_err().to_string(),
            "unknown option box (see --help)"
        );
        assert_eq!(
            parsed(&["-h=1"]),
            Err(ParseError::Unknown("-h=1".to_owned()))
        );
    }

    #[test]
    fn help_stops_the_parsing_where_it_stands() {
        assert_eq!(parsed(&["--yes", "--help", "--bogus"]), Ok(Parsed::Help));
        assert!(parsed(&["--bogus", "-h"]).is_err());
    }
}
