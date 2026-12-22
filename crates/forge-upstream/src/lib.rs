mod app;
mod domain;
mod error;
#[cfg(test)]
mod patterns;

pub use app::run::{SUBCOMMAND, run};
pub use error::Error;
