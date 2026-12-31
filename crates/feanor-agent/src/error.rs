use std::io;

use feanor_kit::{Coded, ConfigError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("an agent never runs as root: run it as yourself, it asks for sudo when it needs it")]
    Root,
    #[error(
        "no agent is installed: name one in agents.installed of the host file, then run feanor update"
    )]
    NoneInstalled,
    #[error("{name} is not installed; installed: {installed}")]
    NotInstalled { name: String, installed: String },
    #[error(
        "this machine does not know its repository: set update.flake to its git checkout, such as /home/<user>/nixos"
    )]
    NoRepository,
    #[error(
        "update.flake is {flake}, which an agent cannot edit: set it to a git checkout on this machine, such as /home/<user>/nixos"
    )]
    RemoteRepository { flake: String },
    #[error("{path} is not there: clone the repository of this machine into it")]
    MissingRepository { path: String },
    #[error("cannot start {title}: {source}")]
    Start {
        title: String,
        #[source]
        source: io::Error,
    },
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Config(error) => error.code(),
            Self::Root => "AGENT_ROOT_REFUSED",
            Self::NoneInstalled => "AGENT_INSTALLED_NOT_FOUND",
            Self::NotInstalled { .. } => "AGENT_NAME_USAGE",
            Self::NoRepository => "AGENT_REPOSITORY_NOT_FOUND",
            Self::RemoteRepository { .. } => "AGENT_REPOSITORY_CONFIG_INVALID",
            Self::MissingRepository { .. } => "AGENT_CHECKOUT_NOT_FOUND",
            Self::Start { .. } => "AGENT_START_PROVIDER_FAILURE",
        }
    }
}
