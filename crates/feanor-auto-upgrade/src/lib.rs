#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod app;
mod domain;
mod error;
mod infra;
#[cfg(test)]
mod patterns;
mod settings;

pub use app::ports::Ports;
pub use app::upgrade::{Overrides, Paths, run};
pub use error::Error;
pub use feanor_contracts::auto_upgrade::Outcome;
pub use settings::{CONFIG_VARIABLE, Config};
