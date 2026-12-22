#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod app;
mod domain;
mod settings;

pub use app::run::{SUBCOMMAND, run};
