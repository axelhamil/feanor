#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod app;
mod infra;
mod settings;

pub use app::run::{Method, run};
pub use settings::{CONFIG_VARIABLE, Config};
