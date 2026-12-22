#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod app;
mod error;
mod infra;
mod settings;

pub use app::run::{Method, run};
pub use error::Error;
pub use settings::{CONFIG_VARIABLE, Config, RUNTIME_DIRECTORY_VARIABLE};
