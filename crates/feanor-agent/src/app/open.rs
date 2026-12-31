use std::path::Path;

use feanor_kit::Files;

use crate::error::Error;
use crate::settings::{Agent, Config};

#[derive(Debug, PartialEq, Eq)]
pub struct Launch<'a> {
    pub agent: &'a Agent,
    pub repository: &'a Path,
}

pub fn launch<'a>(
    config: &'a Config,
    name: Option<&str>,
    as_root: bool,
    files: &dyn Files,
) -> Result<Launch<'a>, Error> {
    if as_root {
        return Err(Error::Root);
    }

    let agent = pick(config, name)?;
    let repository = repository(config.flake.as_deref(), files)?;

    Ok(Launch { agent, repository })
}

fn pick<'a>(config: &'a Config, name: Option<&str>) -> Result<&'a Agent, Error> {
    if config.agents.is_empty() {
        return Err(Error::NoneInstalled);
    }

    let wanted = name
        .or(config.default.as_deref())
        .ok_or(Error::NoneInstalled)?;

    config
        .agents
        .iter()
        .find(|agent| agent.name == wanted)
        .ok_or_else(|| Error::NotInstalled {
            name: wanted.to_owned(),
            installed: installed(config),
        })
}

fn installed(config: &Config) -> String {
    let names: Vec<&str> = config
        .agents
        .iter()
        .map(|agent| agent.name.as_str())
        .collect();
    names.join(", ")
}

fn repository<'a>(flake: Option<&'a str>, files: &dyn Files) -> Result<&'a Path, Error> {
    let flake = flake.ok_or(Error::NoRepository)?;
    let path = Path::new(flake);

    if !path.is_absolute() {
        return Err(Error::RemoteRepository {
            flake: flake.to_owned(),
        });
    }
    if !files.is_dir(path) {
        return Err(Error::MissingRepository {
            path: flake.to_owned(),
        });
    }

    Ok(path)
}

#[cfg(test)]
mod tests {
    use feanor_testkit::FakeMachine;

    use super::*;

    const CHECKOUT: &str = "/home/alice/nixos";

    fn agent(name: &str) -> Agent {
        Agent {
            name: name.to_owned(),
            ..Agent::default()
        }
    }

    fn machine_config() -> Config {
        Config {
            flake: Some(CHECKOUT.to_owned()),
            default: Some("opencode".to_owned()),
            agents: vec![agent("claude-code"), agent("opencode")],
        }
    }

    fn opened(config: &Config, name: Option<&str>) -> Result<(String, String), String> {
        let machine = FakeMachine::new().dir(CHECKOUT);
        launch(config, name, false, &machine)
            .map(|launch| {
                (
                    launch.agent.name.clone(),
                    launch.repository.display().to_string(),
                )
            })
            .map_err(|error| error.to_string())
    }

    #[test]
    fn the_default_agent_opens_in_the_machine_repository_unless_another_is_named() {
        let config = machine_config();

        assert_eq!(
            opened(&config, None),
            Ok(("opencode".to_owned(), CHECKOUT.to_owned()))
        );
        assert_eq!(
            opened(&config, Some("claude-code")),
            Ok(("claude-code".to_owned(), CHECKOUT.to_owned()))
        );
    }

    #[test]
    fn an_agent_that_is_not_installed_is_refused_with_the_ones_that_are() {
        let refused = opened(&machine_config(), Some("amp")).unwrap_err();

        assert!(refused.contains("amp is not installed"));
        assert!(refused.contains("claude-code, opencode"));
    }

    #[test]
    fn a_machine_without_an_agent_says_how_to_add_one() {
        let config = Config {
            default: None,
            agents: Vec::new(),
            ..machine_config()
        };

        assert!(
            opened(&config, None)
                .unwrap_err()
                .contains("agents.installed")
        );
    }

    #[test]
    fn root_never_opens_an_agent() {
        let machine = FakeMachine::new().dir(CHECKOUT);

        assert!(matches!(
            launch(&machine_config(), None, true, &machine),
            Err(Error::Root)
        ));
    }

    #[test]
    fn a_repository_the_agent_cannot_edit_is_refused_with_what_to_do() {
        for (flake, advice) in [
            (None, "set update.flake"),
            (Some("github:alice/nixos"), "set it to a git checkout"),
            (Some("/home/alice/elsewhere"), "clone the repository"),
        ] {
            let config = Config {
                flake: flake.map(str::to_owned),
                ..machine_config()
            };

            let refused = opened(&config, None).unwrap_err();

            assert!(refused.contains(advice), "{refused}");
        }
    }
}
